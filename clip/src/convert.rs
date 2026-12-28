//! Makes a verified Among Us package runnable: reads its Java classes, converts
//! them, points native loading at DroidBridge and lays out the two sandboxes.
use crate::{progress::Progress, run::{offline, output}, Result};
use std::{collections::BTreeSet, ffi::OsString, fs, io::{Read, Write}, os::unix::fs::PermissionsExt, path::Path, process::Command};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

pub const PACKAGE: &str = "com.innersloth.spacemafia";
/// SHA-256 of Innersloth's signing certificate.
pub const SIGNER: &str = "67a4df80b1d9a488ffdb100754841fd83f909c7c73df16e2468cec75ab81c58a";
pub const APKS: [&str; 3] = ["base.apk", "split_config.arm64_v8a.apk", "split_UnityDataAssetPack.apk"];
pub const MEMBERS: [&str; 3] = ["member-0.apk", "member-1.apk", "member-2.apk"];
pub const ASSET_BUDGET: &str = "--asset-split-budget=1300000000";
const ENTRY: &str = "libmain.so";
const LARGEST_JAR: u64 = 128 << 20;

type Zip = ZipArchive<std::io::BufReader<fs::File>>;
fn open(path: &Path) -> Result<Zip> { Ok(ZipArchive::new(std::io::BufReader::new(fs::File::open(path)?))?) }

fn aapt(runtime: &Path, apk: &Path, args: [&str; 2], file: &[&str]) -> Result<String> {
    let folder = apk.parent().ok_or("no folder")?;
    let inside = Path::new("/apk").join(apk.file_name().ok_or("no name")?);
    let mut command = offline(&[(&runtime.join("aapt"), "/aapt"), (folder, "/apk")]);
    command.arg("/aapt/aapt2").args(["dump", args[0]]).arg(inside).args(file);
    let text = String::from_utf8(output(&mut command)?)?;
    if !args[1].is_empty() && text.trim() != args[1] { return Err(format!("{} belongs to another app", apk.display()).into()); }
    Ok(text)
}

/// Check who signed the package. Returns its version code and name.
pub fn verify(runtime: &Path, apks: &Path) -> Result<(u64, String)> {
    for name in APKS {
        let mut command = offline(&[(&runtime.join("jre"), "/jre"), (&runtime.join("java"), "/java"), (apks, "/apk")]);
        command.args(["/jre/bin/java", "-XX:+UseSerialGC", "-Xmx256m", "-jar", "/java/apksigner.jar", "verify", "--min-sdk-version", "24", "--verbose", "--print-certs"])
            .arg(format!("/apk/{name}"));
        let report = output(&mut command)
            .map_err(|e| if e.to_string().contains("DOES NOT VERIFY") { format!("{name} was changed after Innersloth signed it").into() } else { e })?;
        let report = String::from_utf8(report)?;
        let has = |line: &str| report.lines().any(|l| l == line);
        let signers: Vec<_> = report.lines().filter(|l| l.starts_with("Signer #")).filter_map(|l| l.split_once(" certificate SHA-256 digest: ")).map(|(_, d)| d).collect();
        if !has("Verified using v2 scheme (APK Signature Scheme v2): true") || !has("Verified using v3 scheme (APK Signature Scheme v3): true") || signers != [SIGNER] {
            return Err(format!("{name} is not signed by Innersloth").into());
        }
        aapt(runtime, &apks.join(name), ["packagename", PACKAGE], &[])?;
    }
    let mut versions = Vec::new();
    for name in APKS {
        let manifest = aapt(runtime, &apks.join(name), ["xmltree", ""], &["--file", "AndroidManifest.xml"])?;
        let value = |attribute: &str| manifest.lines().find(|l| l.contains(&format!("android:{attribute}("))).and_then(|l| l.rsplit_once(")=")).map(|(_, v)| v);
        let code: u64 = value("versionCode").and_then(|v| v.split(' ').next()?.parse().ok()).ok_or("the package has no version")?;
        versions.push((code, value("versionName").and_then(|v| v.split('"').nth(1)).unwrap_or_default().to_string()));
    }
    if versions.iter().any(|v| v.0 != versions[0].0) { return Err("the package mixes different versions".into()); }
    let (code, name) = versions.swap_remove(0);
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b)) { return Err("the package has a strange version name".into()); }
    Ok((code, name))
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
            if !classes.insert(format!("{name}.class")) { return Err("the game defines a class twice".into()); }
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

/// The native methods that DroidBridge connects; the game runs without the rest.
fn connected((owner, name, signature, _): &Native) -> bool {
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
fn inspect(base: &Path) -> Result<(BTreeSet<String>, String)> {
    let mut apk = open(base)?;
    let (mut classes, mut natives) = (BTreeSet::new(), Vec::new());
    let names: Vec<String> = apk.file_names().filter(|n| n.starts_with("classes") && n.ends_with(".dex")).map(String::from).collect();
    for name in names {
        let member = apk.by_name(&name)?;
        let mut dex = Vec::new();
        member.take(LARGEST_JAR).read_to_end(&mut dex)?;
        Dex(&dex).read(&mut classes, &mut natives)?;
    }
    let lines: BTreeSet<_> = natives.iter().filter(|n| connected(n)).map(|(owner, name, signature, mode)| format!("{owner}\t{name}\t{signature}\t{mode}\n")).collect();
    if lines.is_empty() { return Err("the game no longer uses Unity's usual Android start-up code".into()); }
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
        if owner == b"java/lang/Runtime" { return Err("the game loads native code in a new way".into()); }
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
    if &classes != expected { return Err("the conversion lost some of the game's classes".into()); }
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
        if total > 2 * LARGEST_JAR { return Err("the converted game is too large".into()); }
        if name.ends_with(".class") {
            if let Some(linked) = relink(&data).map_err(|e| format!("{name}: {e}"))? { data = linked; changed += 1; }
        }
        if name.ends_with('/') { continue; }
        out.start_file(name, options)?;
        out.write_all(&data)?;
    }
    out.finish()?.flush()?;
    if changed == 0 { return Err("the game no longer loads its native code in the usual way".into()); }
    Ok(())
}

/// The game's own icon, for the applications menu.
pub fn icon(apks: &Path) -> Result<Vec<u8>> {
    let mut icon = Vec::new();
    open(&apks.join(APKS[0]))?.by_name("res/mipmap-xxxhdpi-v4/app_icon.png")?.take(1 << 20).read_to_end(&mut icon)?;
    Ok(icon)
}

/// One archive with the three APKs stored as they are, which the game reads from.
fn bundle(apks: &Path) -> Result<()> {
    let to = apks.join("selected.apkm");
    if to.exists() { return Ok(()); }
    let partial = apks.join("selected.part");
    let mut out = ZipWriter::new(fs::File::create(&partial)?);
    for (apk, member) in APKS.iter().zip(MEMBERS) {
        out.start_file(member, SimpleFileOptions::default().compression_method(CompressionMethod::Stored))?;
        std::io::copy(&mut fs::File::open(apks.join(apk))?, &mut out)?;
    }
    out.finish()?.sync_all()?;
    // The checks that follow insist on a file that nothing writes to.
    fs::set_permissions(&partial, fs::Permissions::from_mode(0o400))?;
    fs::rename(partial, to)?;
    Ok(())
}

/// Prepare the package in `apks` into the new folder `out`.
pub fn convert(runtime: &Path, apks: &Path, out: &Path, progress: &mut Progress) -> Result<()> {
    for folder in ["", "boot", "guest", "in", "out"] { crate::private_dir(&out.join(folder))?; }
    let java = runtime.join("java");
    let base = apks.join(APKS[0]);
    let (classes, natives) = inspect(&base)?;
    fs::write(out.join("boot/native-declarations.txt"), natives)?;
    fs::write(out.join("boot/AndroidManifest.dump"), aapt(runtime, &base, ["xmltree", ""], &["--file", "AndroidManifest.xml"])?)?;
    fs::write(out.join("boot/resources.dump"), aapt(runtime, &base, ["resources", ""], &[])?)?;
    fs::copy(java.join("compat.jar"), out.join("boot/compat.jar"))?;
    fs::copy(runtime.join("runtime/libddb_live_jni.so"), out.join("boot/libddb_live_jni.so"))?;

    progress.say("Converting the game's Java code");
    fs::copy(java.join("compat.jar"), out.join("in/compat.jar"))?;
    fs::copy(java.join("dex2jvm.jar"), out.join("in/converter.jar"))?;
    fs::hard_link(&base, out.join("in/base.apk"))?;
    let mut command = crate::run::jvm(&runtime.join("jre"), &out.join("in"), &out.join("out"), crate::run::CONVERT);
    command.args(["-jar", "/input/converter.jar", "/input/base.apk", "/out/guest.jar", "--classpath", "/input/compat.jar", "--threads", "1"]);
    output(&mut command)?;
    relink_jar(&out.join("out/guest.jar"), &out.join("boot/guest.jar"), &classes)?;
    for folder in ["in", "out"] { fs::remove_dir_all(out.join(folder))?; }

    progress.say("Checking the game's native code");
    bundle(apks)?;
    let guest = out.join("guest");
    let mut command = Command::new(runtime.join("jre/bin/java"));
    let mut path = OsString::from(java.join("broker"));
    path.push(":");
    path.push(java.join("apksigner.jar"));
    command.args(["-XX:+UseSerialGC", "-Xmx256m", "-cp"]).arg(path).args(["StageInstalledNative", "--ndk-combined-v1", "--native-budget=268435456", "--inflate-v1", ASSET_BUDGET]);
    // Libraries that the game opens by name while it runs.
    for name in open(&apks.join(APKS[1]))?.file_names().filter_map(|n| n.strip_prefix("lib/arm64-v8a/")) {
        if ["libunity.so", "libil2cpp.so", "libEOSSDK.so", "lib_burst_generated.so", "libc++_shared.so"].contains(&name) { command.arg(format!("--dynamic-module={name}")); }
    }
    command.arg(runtime.join("bin/ddb-nested-apk-reader")).arg(apks.join("selected.apkm")).args([PACKAGE, SIGNER, ENTRY]).arg(&guest).args(MEMBERS);
    let admitted = String::from_utf8(output(&mut command)?)?;
    let mut libraries: Vec<&str> = admitted.lines().filter_map(|l| l.strip_prefix("DDB runtime dependency: ")).collect();
    libraries.push("libGLESv2.so"); // Unity opens this one by name.
    for library in libraries {
        let from = runtime.join("ndk").join(library);
        if library.contains('/') || !from.exists() { return Err(format!("this version of the game needs {library}, which AmongUsClip does not have").into()); }
        fs::copy(from, guest.join(library))?;
    }
    fs::copy(runtime.join("runtime/bionic_jni_harness"), guest.join("bionic_jni_harness"))?;
    for name in APKS { fs::hard_link(apks.join(name), guest.join(name))?; }
    fs::hard_link(guest.join(ENTRY), guest.join("libddb_admitted_module.so"))?;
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
    fn damaged_dex_is_an_error() {
        let mut dex = vec![0xff; 200];
        dex[..8].copy_from_slice(b"dex\n035\0");
        dex[32..36].copy_from_slice(&200u32.to_le_bytes());
        dex[40..44].copy_from_slice(&0x12345678u32.to_le_bytes());
        assert!(Dex(&dex).read(&mut BTreeSet::new(), &mut Vec::new()).is_err());
    }
}
