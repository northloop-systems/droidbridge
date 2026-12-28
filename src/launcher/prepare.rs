//! Makes an app runnable: checks its signatures, reads its Java classes, converts
//! them, points native loading at the bridge and lays out the two sandboxes.
use super::{run::{offline, output}, Result};
use std::{collections::BTreeSet, ffi::OsString, fs, io::{Read, Write}, os::unix::fs::PermissionsExt, path::Path, process::Command};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

/// The most that the parts of one app may hold, for the checks in java/broker.
pub const ASSET_BUDGET: &str = "--asset-split-budget=1300000000";
pub const LARGEST_APK: u64 = 1700 << 20;
const LARGEST_JAR: u64 = 128 << 20;
/// What starts a Unity app. For other apps the entry is guessed.
const UNITY: &str = "libmain.so";

pub type Zip = ZipArchive<std::io::BufReader<fs::File>>;
pub fn open(path: &Path) -> Result<Zip> { Ok(ZipArchive::new(std::io::BufReader::new(fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?))?) }

/// Whose app this is, as in the file `app` next to its APKs. `original` is its
/// maker, and `signer` too unless the app is patched.
pub struct App { pub package: String, pub code: u64, pub version: String, pub signer: String, pub original: String, pub splits: Vec<String>, pub entry: String }

impl App {
    pub fn text(&self) -> String {
        let mut text = format!("package={}\nversion_code={}\nversion={}\nsigner={}\n", self.package, self.code, self.version, self.signer);
        if self.original != self.signer { text += &format!("original_signer={}\n", self.original); }
        for split in &self.splits { text += &format!("split={split}\n"); }
        text
    }
    pub fn read(folder: &Path) -> Result<Self> {
        let text = fs::read_to_string(folder.join("app")).map_err(|_| format!("{} has no app", folder.display()))?;
        let all = |name: &'static str| text.lines().filter_map(move |l| l.split_once('=')).filter(move |l| l.0 == name).map(|l| l.1.to_string());
        let one = |name| all(name).next().ok_or("damaged app folder");
        let signer = one("signer")?;
        Ok(Self { original: all("original_signer").next().unwrap_or_else(|| signer.clone()), signer, package: one("package")?, code: one("version_code")?.parse()?, version: one("version")?, splits: all("split").collect(), entry: all("entry").next().unwrap_or_default() })
    }
    /// The base APK first, then the others.
    pub fn apks(&self) -> impl Iterator<Item = &str> { std::iter::once("base.apk").chain(self.splits.iter().map(String::as_str)) }
    /// The names of the same APKs in selected.apkm.
    pub fn members(&self) -> Vec<String> { (0..=self.splits.len()).map(|i| format!("member-{i}.apk")).collect() }
}

fn aapt(runtime: &Path, apk: &Path, what: &str, file: &[&str]) -> Result<String> {
    let folder = apk.parent().ok_or("no folder")?;
    let inside = Path::new("/apk").join(apk.file_name().ok_or("no name")?);
    let mut command = offline(&[(&runtime.join("aapt"), "/aapt"), (folder, "/apk")]);
    command.arg("/aapt/aapt2").args(["dump", what]).arg(inside).args(file);
    Ok(String::from_utf8(output(&mut command)?)?)
}

/// The certificate that signed an APK.
pub fn signer(runtime: &Path, apk: &Path, name: &str) -> Result<String> {
    let mut command = offline(&[(&runtime.join("jre"), "/jre"), (&runtime.join("java"), "/java"), (apk.parent().ok_or("no folder")?, "/apk")]);
    command.args(["/jre/bin/java", "-XX:+UseSerialGC", "-Xmx256m", "-jar", "/java/apksigner.jar", "verify", "--min-sdk-version", "24", "--verbose", "--print-certs"])
        .arg(Path::new("/apk").join(apk.file_name().ok_or("no name")?));
    let report = output(&mut command).map_err(|e| if e.to_string().contains("DOES NOT VERIFY") { format!("{name} was changed after it was signed").into() } else { e })?;
    let report = String::from_utf8(report)?;
    let has = |line: &str| report.lines().any(|l| l == line);
    if !has("Verified using v2 scheme (APK Signature Scheme v2): true") && !has("Verified using v3 scheme (APK Signature Scheme v3): true") { return Err(format!("{name} only has an old kind of signature").into()); }
    let signers: Vec<_> = report.lines().filter(|l| l.starts_with("Signer #")).filter_map(|l| l.split_once(" certificate SHA-256 digest: ")).map(|(_, d)| d).collect();
    match signers[..] { [one] if one.len() == 64 && one.bytes().all(|b| b.is_ascii_hexdigit()) => Ok(one.into()), _ => Err(format!("{name} does not have exactly one signer").into()) }
}

fn plain(text: &str) -> bool { !text.is_empty() && text.len() <= 128 && !text.starts_with('.') && text.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b)) }

/// Whether this computer needs the APK that a bundle gives this name. Languages,
/// screen densities and other processors have their own.
fn needed(name: &str) -> bool {
    let name = name.rsplit('/').next().unwrap_or(name);
    let Some(name) = name.strip_suffix(".apk") else { return false };
    let name = name.strip_prefix("split_").unwrap_or(name);
    !name.starts_with("config.") && !name.contains(".config.") || name.ends_with("config.arm64_v8a")
}

/// The best screen density part of these. Some apps insist on having one.
fn density(names: &[String]) -> Option<String> {
    ["xxhdpi", "xhdpi", "xxxhdpi", "hdpi", "tvdpi", "mdpi", "ldpi"].iter().find_map(|d| names.iter().find(|n| n.rsplit('/').next().is_some_and(|n| n.trim_start_matches("split_") == format!("config.{d}.apk"))).cloned())
}

fn write(reader: &mut dyn Read, size: u64, to: &Path) -> Result<()> {
    if size > LARGEST_APK { return Err("the package is too large".into()); }
    let mut out = fs::File::create_new(to)?;
    if std::io::copy(&mut reader.take(size), &mut out)? != size { return Err("the package is damaged".into()); }
    Ok(())
}

/// Take the needed APKs out of a file or folder and check their signatures.
pub fn unpack(runtime: &Path, source: &Path, into: &Path) -> Result<App> {
    super::private_dir(into)?;
    let mut count = 0;
    let mut place = || { count += 1; if count > 8 { Err("the package has too many parts") } else { Ok(into.join(format!("part-{count}.apk"))) } };
    let mut parts = Vec::new();
    let (mut arm64, mut other) = (false, false);
    if source.is_dir() {
        let entries: Vec<_> = fs::read_dir(source)?.flatten().collect();
        let screen = density(&entries.iter().filter_map(|e| e.file_name().to_str().map(String::from)).collect::<Vec<_>>());
        for entry in entries {
            let Some(name) = entry.file_name().to_str().map(String::from).filter(|n| needed(n) || screen.as_ref() == Some(n)) else { continue };
            let to = place()?;
            write(&mut fs::File::open(entry.path())?, entry.metadata()?.len(), &to)?;
            parts.push((name, to));
        }
    } else {
        let mut bundle = open(source).map_err(|e| format!("this is not an Android app: {e}"))?;
        if bundle.index_for_name("AndroidManifest.xml").is_some() {
            let to = place()?;
            write(&mut fs::File::open(source)?, fs::metadata(source)?.len(), &to)?;
            parts.push(("the APK".into(), to));
        } else {
            let screen = density(&bundle.file_names().map(String::from).collect::<Vec<_>>());
            for index in 0..bundle.len() {
                let mut member = bundle.by_index(index)?;
                let (name, size) = (member.name().to_string(), member.size());
                if name.ends_with(".obb") { return Err("the app keeps files in an .obb, which DroidBridge does not support yet".into()); }
                if !needed(&name) && screen.as_ref() != Some(&name) {
                    if ["armeabi_v7a.apk", "x86.apk", "x86_64.apk"].iter().any(|a| name.ends_with(&format!("config.{a}"))) { other = true; }
                    continue;
                }
                arm64 |= name.ends_with("config.arm64_v8a.apk");
                let to = place()?;
                write(&mut member, size, &to)?;
                parts.push((name, to));
            }
        }
    }
    if other && !arm64 { return Err("this file is for another kind of processor. DroidBridge needs the arm64-v8a version of the app".into()); }
    let mut found: Option<App> = None;
    let mut base = false;
    let mut screens = (false, Vec::new());
    let mut splits = Vec::new();
    for (name, path) in &parts {
        let signer = signer(runtime, path, name)?;
        let manifest = aapt(runtime, path, "xmltree", &["--file", "AndroidManifest.xml"])?;
        let value = |attribute: &str| manifest.lines().map(str::trim_start).find_map(|l| l.strip_prefix("A: ")?.strip_prefix(attribute)).map(String::from);
        let text = |attribute: &str| value(&format!("{attribute}=")).and_then(|v| Some(v.split('"').nth(1)?.to_string()));
        let number = |name: &str| value(&format!("http://schemas.android.com/apk/res/android:{name}(")).and_then(|v| v.split_once(")=")?.1.split(' ').next()?.parse::<u64>().ok());
        let package = text("package").filter(|p| plain(p)).ok_or("the package has a strange name")?;
        let code = number("versionCode").ok_or("the package has no version")?;
        if found.as_ref().is_some_and(|a| a.package != package || a.code != code || a.signer != signer) { return Err("the package mixes different apps or versions".into()); }
        let app = found.get_or_insert(App { package, code, original: signer.clone(), signer, version: String::new(), splits: Vec::new(), entry: String::new() });
        screens.0 |= text("http://schemas.android.com/apk/res/android:requiredSplitTypes(0x0101064e)").is_some_and(|t| t.contains("density"));
        let role = match text("split") {
            None if base => return Err("the package has two base APKs".into()),
            None => {
                base = true;
                app.version = value("http://schemas.android.com/apk/res/android:versionName(").and_then(|v| Some(v.split('"').nth(1)?.to_string())).filter(|v| plain(v)).unwrap_or_else(|| code.to_string());
                "base.apk".into()
            }
            Some(split) if plain(&split) => {
                if split.starts_with("config.") && split.ends_with("dpi") { screens.1.push(format!("split_{split}.apk")); }
                splits.push(format!("split_{split}.apk")); format!("split_{split}.apk") }
            Some(_) => return Err("the package has a part with a strange name".into()),
        };
        if into.join(&role).exists() { return Err("the package has the same part twice".into()); }
        fs::rename(path, into.join(role))?;
    }
    let mut app = found.filter(|_| base).ok_or("this file has no complete Android app")?;
    if !screens.0 {
        for part in &screens.1 { fs::remove_file(into.join(part))?; }
        splits.retain(|s| !screens.1.contains(s));
    }
    splits.sort();
    app.splits = splits;
    fs::write(into.join("app"), app.text())?;
    Ok(app)
}

/// Reads a DEX file: its class names, and its native methods.
struct Dex<'a>(&'a [u8]);
pub type Native = (String, String, String, char);

impl Dex<'_> {
    fn bytes(&self, at: usize, n: usize) -> Result<&[u8]> { Ok(at.checked_add(n).and_then(|end| self.0.get(at..end)).ok_or("damaged DEX file")?) }
    fn u16(&self, at: usize) -> Result<usize> { Ok(u16::from_le_bytes(self.bytes(at, 2)?.try_into()?) as usize) }
    fn u32(&self, at: usize) -> Result<usize> { Ok(u32::from_le_bytes(self.bytes(at, 4)?.try_into()?) as usize) }
    fn uleb(&self, at: &mut usize) -> Result<usize> {
        let mut value = 0;
        for shift in (0..35).step_by(7) {
            let byte = self.bytes(*at, 1)?[0] as usize;
            *at += 1;
            value |= (byte & 127) << shift;
            if byte < 128 { return Ok(value); }
        }
        Err("damaged DEX file".into())
    }
    /// Entry `index` of the table whose size and offset are at `header`.
    fn row(&self, header: usize, index: usize, width: usize) -> Result<usize> {
        if index >= self.u32(header)? { return Err("damaged DEX file".into()); }
        Ok(self.u32(header + 4)? + index * width)
    }
    fn string(&self, index: usize) -> Result<String> {
        let mut at = self.u32(self.row(56, index, 4)?)?;
        self.uleb(&mut at)?;
        let rest = self.0.get(at..).ok_or("damaged DEX file")?;
        let end = rest.iter().take(1024).position(|b| *b == 0).ok_or("damaged DEX file")?;
        Ok(std::str::from_utf8(&rest[..end])?.into())
    }
    fn kind(&self, index: usize) -> Result<String> { self.string(self.u32(self.row(64, index, 4)?)?) }

    fn read(&self, classes: &mut BTreeSet<String>, natives: &mut Vec<Native>) -> Result<()> {
        if !self.0.starts_with(b"dex\n0") || self.u32(32)? != self.0.len() || self.u32(40)? != 0x12345678 { return Err("unsupported DEX file".into()); }
        for index in 0..self.u32(96)? {
            let entry = self.row(96, index, 32)?;
            let owner = self.kind(self.u32(entry)?)?;
            let name = owner.strip_prefix('L').and_then(|n| n.strip_suffix(';')).ok_or("damaged DEX file")?;
            if !classes.insert(format!("{name}.class")) { return Err("the app defines a class twice".into()); }
            let mut at = self.u32(entry + 24)?;
            if at == 0 { continue; }
            let mut sizes = [0; 4];
            for size in &mut sizes { *size = self.uleb(&mut at)?; }
            for _ in 0..sizes[0] + sizes[1] { self.uleb(&mut at)?; self.uleb(&mut at)?; }
            for count in &sizes[2..] {
                let mut method = 0;
                for _ in 0..*count {
                    method += self.uleb(&mut at)?;
                    let flags = self.uleb(&mut at)?;
                    self.uleb(&mut at)?;
                    if flags & 0x100 == 0 { continue; }
                    let row = self.row(88, method, 8)?;
                    let proto = self.row(72, self.u16(row + 2)?, 12)?;
                    let mut signature = String::from("(");
                    let list = self.u32(proto + 8)?;
                    if list != 0 { for i in 0..self.u32(list)?.min(255) { signature += &self.kind(self.u16(list + 4 + 2 * i)?)?; } }
                    signature = signature + ")" + &self.kind(self.u32(proto + 4)?)?;
                    natives.push((name.into(), self.string(self.u32(row + 4)?)?, signature, if flags & 8 != 0 { 'S' } else { 'I' }));
                }
            }
        }
        Ok(())
    }
}

/// The arguments and results that the bridge can pass, as in runtime/bridge/src/general.rs.
const SIGNATURES: &str = "()V ()I ()J ()Z (I)V (I)I (I)J (I)Z (J)V (J)I (J)J (J)Z (Z)V (Z)I (Z)J (Z)Z (Ljava/lang/String;)V (II)V (JJ)V (JJZ)V \
    ([B)V ([I)V ()[B ()[I ([B)[B ([I)[I ()Ljava/lang/String; (Ljava/lang/String;)Ljava/lang/String; (Landroid/content/Context;)V (Landroid/view/Surface;)V \
    (Ljava/lang/String;)Z (IIII)V (JJJJ)V";

/// The native methods that DroidBridge connects; the app runs without the rest.
fn connected((owner, name, signature, _): &Native, unity: bool) -> bool {
    if !unity { return SIGNATURES.split_whitespace().any(|s| s == signature); }
    let method = (name.as_str(), signature.as_str());
    match owner.strip_prefix("com/unity3d/player/").unwrap_or("") {
        "NativeLoader" => matches!(method, ("load", "(Ljava/lang/String;)Z") | ("unload", "()Z")),
        "Camera2Wrapper" => matches!(method, ("initCamera2Jni" | "deinitCamera2Jni", "()V")),
        "HFPStatus" => matches!(method, ("initHFPStatusJni" | "deinitHFPStatusJni", "()V")),
        "OrientationLockListener" => method == ("nativeUpdateOrientationLockState", "(I)V"),
        "UnityPlayer" => matches!(method, ("nativeFocusChanged", "(Z)V") | ("nativeResume" | "nativeSendSurfaceChangedEvent", "()V")
            | ("nativeGetNoWindowMode" | "nativeRender", "()Z") | ("nativeRecreateGfxState", "(ILandroid/view/Surface;)V") | ("initJni", "(Landroid/content/Context;)V")),
        _ => false,
    }
}

/// Class names in the package, and the list of native methods for the bridge.
fn inspect(base: &Path, unity: bool) -> Result<(BTreeSet<String>, String)> {
    let mut apk = open(base)?;
    let (mut classes, mut natives) = (BTreeSet::new(), Vec::new());
    let names: Vec<String> = apk.file_names().filter(|n| n.starts_with("classes") && n.ends_with(".dex")).map(String::from).collect();
    for name in names {
        let member = apk.by_name(&name)?;
        let mut dex = Vec::new();
        member.take(LARGEST_JAR).read_to_end(&mut dex)?;
        Dex(&dex).read(&mut classes, &mut natives)?;
    }
    let mut lines: BTreeSet<_> = natives.iter().filter(|n| connected(n, unity)).map(|(owner, name, signature, mode)| format!("{owner}\t{name}\t{signature}\t{mode}\n")).collect();
    if !unity {
        // The bridge has room for 32 classes and 128 methods.
        let mut owners = BTreeSet::new();
        let mut left = 128;
        lines.retain(|l| { let owner = l.split('\t').next().unwrap_or(""); if !owners.contains(owner) && owners.len() == 32 || left == 0 { return false; } owners.insert(owner.to_string()); left -= 1; true });
        println!("Connected {} of its {} native methods", lines.len(), natives.len());
    }
    if lines.is_empty() { return Err("the app has no native methods that DroidBridge can connect".into()); }
    Ok((classes, lines.into_iter().collect()))
}

/// Send System.load and System.loadLibrary to DroidBridge's loader. Only the class
/// that those two references name changes; the code itself stays as it was.
fn relink(class: &[u8]) -> Result<Option<Vec<u8>>> {
    const HOOK: &[u8] = b"ddb/runtime/NativeLoad";
    let bad = "damaged class file";
    let u16_at = |at: usize| class.get(at..at + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as usize).ok_or(bad);
    if !class.starts_with(b"\xca\xfe\xba\xbe") { return Err(bad.into()); }
    let count = u16_at(8)?;
    let mut entries = vec![(0u8, 0usize); count.max(1)];
    let (mut at, mut index) = (10, 1);
    while index < count {
        let tag = *class.get(at).ok_or(bad)?;
        entries[index] = (tag, at + 1);
        at += 1 + match tag { 1 => 2 + u16_at(at + 1)?, 3 | 4 | 9..=12 | 17 | 18 => 4, 5 | 6 => 8, 7 | 8 | 16 | 19 | 20 => 2, 15 => 3, _ => return Err(bad.into()) };
        index += if matches!(tag, 5 | 6) { 2 } else { 1 };
    }
    let entry = |index: usize, tag: u8| entries.get(index).filter(|e| e.0 == tag).map(|e| e.1).ok_or(bad);
    let text = |index: usize| { let at = entry(index, 1)?; class.get(at + 2..at + 2 + u16_at(at)?).ok_or(bad) };
    let mut out = class.to_vec();
    let mut changed = false;
    for (tag, at) in entries.iter().copied().filter(|e| e.0 == 10) {
        debug_assert_eq!(tag, 10);
        let owner = text(u16_at(entry(u16_at(at)?, 7)?)?)?;
        let method = entry(u16_at(at + 2)?, 12)?;
        let (name, signature) = (text(u16_at(method)?)?, text(u16_at(method + 2)?)?);
        if !matches!(name, b"load" | b"loadLibrary") || signature != b"(Ljava/lang/String;)V" { continue; }
        if owner == b"java/lang/Runtime" { return Err("the app loads native code in an unsupported way".into()); }
        if owner != b"java/lang/System" { continue; }
        out[at..at + 2].copy_from_slice(&u16::try_from(count + 1)?.to_be_bytes());
        changed = true;
    }
    if !changed { return Ok(None); }
    out[8..10].copy_from_slice(&u16::try_from(count + 2)?.to_be_bytes());
    let mut extra = vec![1];
    extra.extend((HOOK.len() as u16).to_be_bytes());
    extra.extend(HOOK);
    extra.push(7);
    extra.extend((count as u16).to_be_bytes());
    out.splice(at..at, extra);
    Ok(Some(out))
}

/// Copy the converted classes, relinked, after checking that none is missing.
fn relink_jar(from: &Path, to: &Path, expected: &BTreeSet<String>) -> Result<()> {
    let mut jar = open(from)?;
    let classes: BTreeSet<_> = jar.file_names().filter(|n| n.ends_with(".class")).map(String::from).collect();
    if &classes != expected { return Err("the conversion lost some of the app's classes".into()); }
    let mut out = ZipWriter::new(std::io::BufWriter::new(fs::File::create_new(to)?));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated).compression_level(Some(1));
    let mut total = 0;
    let mut changed = 0;
    for index in 0..jar.len() {
        let member = jar.by_index(index)?;
        let name = member.name().to_string();
        let mut data = Vec::new();
        member.take(LARGEST_JAR).read_to_end(&mut data)?;
        total += data.len() as u64;
        if total > 2 * LARGEST_JAR { return Err("the converted app is too large".into()); }
        if name.ends_with(".class") {
            if let Some(linked) = relink(&data).map_err(|e| format!("{name}: {e}"))? { data = linked; changed += 1; }
        }
        if name.ends_with('/') { continue; }
        out.start_file(name, options)?;
        out.write_all(&data)?;
    }
    out.finish()?.flush()?;
    if changed == 0 { return Err("the app does not load its native code in the usual way".into()); }
    Ok(())
}

/// One archive with the APKs stored as they are, which the app reads from.
fn bundle(apks: &Path, app: &App, to: &Path) -> Result<()> {
    let mut out = ZipWriter::new(fs::File::create_new(to)?);
    for (apk, member) in app.apks().zip(app.members()) {
        out.start_file(member, SimpleFileOptions::default().compression_method(CompressionMethod::Stored))?;
        std::io::copy(&mut fs::File::open(apks.join(apk))?, &mut out)?;
    }
    out.finish()?.sync_all()?;
    // The checks that follow insist on a file that nothing writes to.
    Ok(fs::set_permissions(to, fs::Permissions::from_mode(0o400))?)
}

/// The same file in two places, without a copy where that is possible.
fn link(from: &Path, to: &Path) -> Result<()> {
    if fs::hard_link(from, to).is_err() { fs::copy(from, to)?; }
    Ok(())
}

/// The library that starts the app: Unity's, or else the largest, because the
/// others are usually helpers.
fn entry(apks: &Path, app: &App, libraries: &BTreeSet<String>) -> Result<String> {
    if libraries.contains(UNITY) { return Ok(UNITY.into()); }
    let mut largest = None;
    let mut others = BTreeSet::new();
    for apk in app.apks() {
        let mut apk = open(&apks.join(apk))?;
        for index in 0..apk.len() {
            let file = apk.by_index_raw(index)?;
            let Some((abi, name)) = file.name().strip_prefix("lib/").and_then(|n| n.split_once('/')) else { continue };
            if abi == "arm64-v8a" { largest = largest.max(Some((file.size(), name.to_string()))); } else { others.insert(abi.to_string()); }
        }
    }
    match largest {
        Some((_, name)) => Ok(name),
        None if others.is_empty() => Err("this file has no native code. Either parts of the app are missing, or it is written in Java only, which DroidBridge cannot show yet".into()),
        None => Err(format!("this file only has code for {}. DroidBridge needs the arm64-v8a version", others.into_iter().collect::<Vec<_>>().join(" and ")).into()),
    }
}

/// Prepare the APKs that `unpack` made, into the new folder `out`.
pub fn prepare(runtime: &Path, apks: &Path, out: &Path) -> Result<()> {
    let app = App::read(apks)?;
    if out.exists() { return Err(format!("{} exists already", out.display()).into()); }
    for folder in ["", "boot", "guest", "in", "out"] { super::private_dir(&out.join(folder))?; }
    let java = runtime.join("java");
    let base = apks.join("base.apk");
    println!("Reading the app");
    let mut libraries = BTreeSet::new();
    for apk in app.apks() { libraries.extend(open(&apks.join(apk))?.file_names().filter_map(|n| n.strip_prefix("lib/arm64-v8a/")).map(String::from)); }
    let entry = entry(apks, &app, &libraries)?;
    let unity = entry == UNITY;
    if !unity { println!("Not a Unity app: this will probably not get far. Starting it with {entry}"); }
    libraries.remove(&entry);
    let (classes, natives) = inspect(&base, unity)?;
    fs::write(out.join("boot/native-declarations.txt"), natives)?;
    fs::write(out.join("boot/AndroidManifest.dump"), aapt(runtime, &base, "xmltree", &["--file", "AndroidManifest.xml"])?)?;
    fs::write(out.join("boot/resources.dump"), aapt(runtime, &base, "resources", &[])?)?;
    fs::copy(java.join("compat.jar"), out.join("boot/compat.jar"))?;
    fs::copy(runtime.join("runtime/libddb_live_jni.so"), out.join("boot/libddb_live_jni.so"))?;

    println!("Converting its Java code");
    fs::copy(java.join("compat.jar"), out.join("in/compat.jar"))?;
    fs::copy(java.join("dex2jvm.jar"), out.join("in/converter.jar"))?;
    link(&base, &out.join("in/base.apk"))?;
    let mut command = super::run::jvm(&runtime.join("jre"), &out.join("in"), &out.join("out"), super::run::CONVERT);
    command.args(["-jar", "/input/converter.jar", "/input/base.apk", "/out/guest.jar", "--classpath", "/input/compat.jar", "--threads", "1"]);
    output(&mut command)?;
    relink_jar(&out.join("out/guest.jar"), &out.join("boot/guest.jar"), &classes)?;
    for folder in ["in", "out"] { fs::remove_dir_all(out.join(folder))?; }

    println!("Checking its native code");
    bundle(apks, &app, &out.join("selected.apkm"))?;
    let guest = out.join("guest");
    let mut command = Command::new(runtime.join("jre/bin/java"));
    let mut path = OsString::from(java.join("broker"));
    path.push(":");
    path.push(java.join("apksigner.jar"));
    command.args(["-XX:+UseSerialGC", "-Xmx256m", "-cp"]).arg(path).args(["StageInstalledNative", "--ndk-combined-v1", "--native-budget=536870912", "--inflate-v1", ASSET_BUDGET]);
    // An app may open any of its other libraries by name while it runs.
    for name in &libraries { command.arg(format!("--dynamic-module={name}")); }
    command.arg(runtime.join("bin/ddb-nested-apk-reader")).arg(out.join("selected.apkm")).args([&app.package, &app.signer, &entry]).arg(&guest).args(app.members());
    let admitted = String::from_utf8(output(&mut command)?)?;
    let mut system: Vec<&str> = admitted.lines().filter_map(|l| l.strip_prefix("DDB runtime dependency: ")).collect();
    if !system.contains(&"libGLESv2.so") { system.push("libGLESv2.so"); } // Unity opens this one by name.
    for library in system {
        let from = runtime.join("ndk").join(library);
        if library.contains('/') || !from.exists() { return Err(format!("the app needs Android's {library}, which DroidBridge does not have").into()); }
        fs::copy(from, guest.join(library))?;
    }
    fs::copy(runtime.join("runtime/bionic_jni_harness"), guest.join("bionic_jni_harness"))?;
    let mut list = format!("{}\n", app.package);
    for name in &app.splits { list += &format!("{name}\n"); }
    fs::write(guest.join("app"), list)?;
    for name in app.apks() { link(&apks.join(name), &guest.join(name))?; }
    fs::hard_link(guest.join(&entry), guest.join("libddb_admitted_module.so"))?;
    fs::write(out.join("app"), app.text() + &format!("entry={entry}\n"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A constant pool with one call to OWNER.loadLibrary(String).
    fn class(owner: &[u8]) -> Vec<u8> {
        let mut out = b"\xca\xfe\xba\xbe\0\0\x004\0\x07".to_vec();
        for text in [owner, b"loadLibrary", b"(Ljava/lang/String;)V"] { out.push(1); out.extend((text.len() as u16).to_be_bytes()); out.extend(text); }
        out.extend([7, 0, 1, 12, 0, 2, 0, 3, 10, 0, 4, 0, 5]);
        out.extend(b"BODY");
        out
    }

    #[test]
    fn relinks_only_system_loads() {
        let before = class(b"java/lang/System");
        let after = relink(&before).unwrap().unwrap();
        assert_eq!(after[8..10], [0, 9]);
        assert!(after.ends_with(b"\x01\0\x16ddb/runtime/NativeLoad\x07\0\x07BODY"));
        assert!(after.windows(5).any(|w| w == [10, 0, 8, 0, 5]));
        assert!(relink(&class(b"com/example/Other")).unwrap().is_none());
        assert!(relink(&class(b"java/lang/Runtime")).is_err());
        for end in 0..before.len() - 4 { assert!(relink(&before[..end]).is_err()); }
    }

    #[test]
    fn picks_the_needed_parts() {
        for name in ["base.apk", "com.example.game.apk", "split_config.arm64_v8a.apk", "config.arm64_v8a.apk", "split_UnityDataAssetPack.apk"] { assert!(needed(name), "{name}"); }
        for name in ["config.en.apk", "split_config.xxhdpi.apk", "split_config.x86_64.apk", "icon.png", "split_extra.config.de.apk"] { assert!(!needed(name), "{name}"); }
    }

    #[test]
    fn damaged_dex_is_an_error() {
        let mut dex = vec![0xff; 200];
        dex[..8].copy_from_slice(b"dex\n035\0");
        dex[32..36].copy_from_slice(&200u32.to_le_bytes());
        dex[40..44].copy_from_slice(&0x12345678u32.to_le_bytes());
        assert!(Dex(&dex).read(&mut BTreeSet::new(), &mut Vec::new()).is_err());
    }
}
