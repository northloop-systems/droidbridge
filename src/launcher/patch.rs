//! Changes an app's files: its Java code, native code, assets, anything in its
//! APKs. A patch holds only what is different and names the exact files it was
//! made for, so it contains nothing of the app and never half works. The patched
//! APKs are signed again, with a key that is thrown away. docs/patches.md
//! describes the format.
use super::{prepare::{open, App, Zip, LARGEST_APK}, run::{offline, output}, Result};
use sha2::{Digest, Sha256};
use std::{collections::{BTreeMap, BTreeSet}, fs, io::{self, Read, Write}, path::{Component, Path, PathBuf}};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

/// A patch keeps two versions of a file in memory while it works on it.
const LARGEST_FILE: u64 = 1 << 30;
const LARGEST_LIST: u64 = 16 << 20;
/// zstd finds a difference this far back, enough for the largest file.
const WINDOW: u32 = 31;

fn hash(data: &[u8]) -> String { format!("{:x}", Sha256::digest(data)) }

/// The signature of an APK, which signing it again replaces.
fn signature(name: &str) -> bool {
    let Some(name) = name.strip_prefix("META-INF/") else { return false };
    !name.contains('/') && (name == "MANIFEST.MF" || [".SF", ".RSA", ".DSA", ".EC"].iter().any(|e| name.ends_with(e)))
}

/// A path that stays inside the folder it is used in, and on one line.
fn safe(name: &str) -> bool {
    !name.is_empty() && !name.chars().any(|c| c.is_control() || c == '\\') && Path::new(name).components().all(|c| matches!(c, Component::Normal(_)))
        && name.split('/').all(|part| !part.is_empty() && part != ".")
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Change, Add, Remove }
#[derive(PartialEq, Debug)]
struct Entry { kind: Kind, before: String, after: String, apk: String, name: String }

/// The list of changes in a patch, and the app they are for.
struct List { package: String, code: u64, version: String, signer: String, entries: Vec<Entry> }
impl List {
    fn text(&self) -> String {
        let mut text = format!("format=1\npackage={}\nversion_code={}\nversion={}\nsigner={}\n", self.package, self.code, self.version, self.signer);
        for e in &self.entries {
            text += &match e.kind {
                Kind::Change => format!("change {} {} {}/{}\n", e.before, e.after, e.apk, e.name),
                Kind::Add => format!("add {} {}/{}\n", e.after, e.apk, e.name),
                Kind::Remove => format!("remove {} {}/{}\n", e.before, e.apk, e.name),
            };
        }
        text
    }
    fn parse(text: &str) -> Result<Self> {
        let bad = "the patch is damaged";
        let mut lines = text.lines();
        let mut head = |name: &str| lines.next().and_then(|l| l.split_once('=')).filter(|l| l.0 == name).map(|l| l.1.to_string()).ok_or(bad);
        if head("format")? != "1" { return Err("the patch needs a newer DroidBridge".into()); }
        let mut list = Self { package: head("package")?, code: head("version_code")?.parse()?, version: head("version")?, signer: head("signer")?, entries: Vec::new() };
        let mut seen = BTreeSet::new();
        for line in lines {
            let (kind, rest) = line.split_once(' ').ok_or(bad)?;
            let (kind, hashes) = match kind { "change" => (Kind::Change, 2), "add" => (Kind::Add, 1), "remove" => (Kind::Remove, 1), _ => return Err("the patch needs a newer DroidBridge".into()) };
            let mut parts = rest.splitn(hashes + 1, ' ');
            let mut hash = || parts.next().filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())).map(String::from).ok_or(bad);
            let before = if kind == Kind::Add { String::new() } else { hash()? };
            let after = if kind == Kind::Remove { String::new() } else { hash()? };
            let path = parts.next().ok_or(bad)?;
            let (apk, name) = path.split_once('/').ok_or(bad)?;
            if !safe(apk) || !safe(name) || signature(name) || !seen.insert(path) { return Err(bad.into()); }
            list.entries.push(Entry { kind, before, after, apk: apk.into(), name: name.into() });
        }
        Ok(list)
    }
    fn check(&self, app: &App) -> Result<()> {
        if self.package != app.package { return Err(format!("the patch is for {}, not {}", self.package, app.package).into()); }
        if self.signer != app.original { return Err("the patch is for an app from another maker".into()); }
        if self.code != app.code { return Err(format!("the patch is for version {}, but this is {}", self.version, app.version).into()); }
        Ok(())
    }
}

fn all(mut from: impl Read, size: u64, name: &str) -> Result<Vec<u8>> {
    if size > LARGEST_FILE { return Err(format!("{name} is too large to patch").into()); }
    let mut data = Vec::with_capacity(size as usize);
    from.by_ref().take(size + 1).read_to_end(&mut data)?;
    if data.len() as u64 != size { return Err(format!("{name} is damaged").into()); }
    Ok(data)
}
fn member(apk: &mut Zip, name: &str) -> Result<Option<Vec<u8>>> {
    let Some(index) = apk.index_for_name(name) else { return Ok(None) };
    let file = apk.by_index(index)?;
    let size = file.size();
    all(file, size, name).map(Some)
}

/// What to do to `old` to get `new`.
fn difference(old: &[u8], new: &[u8]) -> Result<Vec<u8>> {
    let mut encoder = zstd::stream::write::Encoder::with_ref_prefix(Vec::new(), 9, old)?;
    encoder.window_log((old.len() + new.len()).max(1 << 20).next_power_of_two().ilog2().min(WINDOW))?;
    encoder.long_distance_matching(true)?;
    encoder.write_all(new)?;
    Ok(encoder.finish()?)
}
fn combine(old: &[u8], difference: impl Read) -> Result<Vec<u8>> {
    let mut decoder = zstd::stream::read::Decoder::with_ref_prefix(io::BufReader::new(difference), old)?;
    decoder.window_log_max(WINDOW)?;
    let mut new = Vec::new();
    decoder.take(LARGEST_FILE + 1).read_to_end(&mut new)?;
    if new.len() as u64 > LARGEST_FILE { return Err("the patch makes a file that is too large".into()); }
    Ok(new)
}

/// Copy the files in the APKs to a folder, to change them there.
pub fn extract(apks: &Path, to: &Path) -> Result<()> {
    let app = App::read(apks)?;
    if to.exists() { return Err(format!("{} exists already", to.display()).into()); }
    for part in app.apks() {
        let mut apk = open(&apks.join(part))?;
        for index in 0..apk.len() {
            let mut file = apk.by_index(index)?;
            let name = file.name().to_string();
            if name.ends_with('/') || signature(&name) { continue; }
            if !safe(&name) { return Err(format!("{part} has a file with a strange name").into()); }
            let path = to.join(part).join(&name);
            fs::create_dir_all(path.parent().ok_or("no folder")?)?;
            io::copy(&mut file, &mut fs::File::create_new(path)?)?;
        }
    }
    Ok(())
}

fn files(folder: &Path, root: &Path, found: &mut BTreeSet<String>) -> Result<()> {
    for entry in fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))? {
        let (path, kind) = { let e = entry?; (e.path(), e.file_type()?) };
        if kind.is_dir() { files(&path, root, found)?; continue; }
        let name = path.strip_prefix(root)?.to_str().filter(|n| safe(n) && kind.is_file()).ok_or_else(|| format!("{} is not a plain file", path.display()))?;
        found.insert(name.into());
    }
    Ok(())
}

/// Whether a file on disk is the same as the one in the APK, without keeping either.
fn same(apk: &mut Zip, name: &str, path: &Path) -> Result<bool> {
    let mut old = apk.by_name(name)?;
    let mut new = fs::File::open(path)?;
    if old.size() != new.metadata()?.len() { return Ok(false); }
    let (mut a, mut b) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    loop {
        let n = old.read(&mut a)?;
        if n == 0 { return Ok(true); }
        new.read_exact(&mut b[..n])?;
        if a[..n] != b[..n] { return Ok(false); }
    }
}

/// Write a patch with the changes in a folder that `extract` made.
pub fn create(apks: &Path, changed: &Path, out: &Path) -> Result<()> {
    let app = App::read(apks)?;
    if app.original != app.signer { return Err("make patches from the original app, not from a patched one".into()); }
    for entry in fs::read_dir(changed).map_err(|e| format!("{}: {e}", changed.display()))? {
        let name = entry?.file_name();
        if !app.apks().any(|a| name == *a) { return Err(format!("{} is not one of the app's APKs", Path::new(&name).display()).into()); }
    }
    let mut list = List { package: app.package.clone(), code: app.code, version: app.version.clone(), signer: app.signer.clone(), entries: Vec::new() };
    let partial = out.with_extension("partial");
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut patch = ZipWriter::new(fs::File::create(&partial).map_err(|e| format!("{}: {e}", partial.display()))?);
    let made = (|| {
        for part in app.apks() {
            let mut apk = open(&apks.join(part))?;
            let root = changed.join(part);
            let mut new = BTreeSet::new();
            files(&root, &root, &mut new)?;
            new.retain(|n| !signature(n));
            let old: BTreeSet<String> = apk.file_names().filter(|n| !n.ends_with('/') && !signature(n)).map(String::from).collect();
            for name in old.union(&new) {
                let path = root.join(name);
                if old.contains(name) && new.contains(name) && same(&mut apk, name, &path)? { continue; }
                let before = if old.contains(name) { member(&mut apk, name)? } else { None };
                let after = if new.contains(name) { Some(all(fs::File::open(&path)?, fs::metadata(&path)?.len(), name)?) } else { None };
                let kind = match (&before, &after) { (Some(_), Some(_)) => Kind::Change, (None, _) => Kind::Add, _ => Kind::Remove };
                println!("{} {part}/{name}", match kind { Kind::Change => "Changed", Kind::Add => "Added", Kind::Remove => "Removed" });
                if let Some(after) = &after {
                    patch.start_file(format!("data/{}", list.entries.len()), stored)?;
                    patch.write_all(&difference(before.as_deref().unwrap_or_default(), after)?)?;
                }
                let sum = |data: &Option<Vec<u8>>| data.as_deref().map(hash).unwrap_or_default();
                list.entries.push(Entry { kind, before: sum(&before), after: sum(&after), apk: part.into(), name: name.clone() });
            }
        }
        if list.entries.is_empty() { return Err("nothing in the folder was changed".into()); }
        patch.start_file("patch", stored)?;
        patch.write_all(list.text().as_bytes())?;
        patch.finish()?.sync_all()?;
        Ok(fs::rename(&partial, out)?)
    })();
    if made.is_err() { let _ = fs::remove_file(&partial); }
    made
}

/// The app's files that patches changed: their new content, or none if removed.
type Changes = BTreeMap<String, BTreeMap<String, Option<Vec<u8>>>>;

fn read(apks: &Path, app: &App, path: &Path, changes: &mut Changes) -> Result<()> {
    let mut patch = open(path)?;
    let size = patch.by_name("patch").map_err(|_| "it is not a DroidBridge patch")?.size();
    if size > LARGEST_LIST { return Err("the patch is damaged".into()); }
    let list = List::parse(std::str::from_utf8(&member(&mut patch, "patch")?.ok_or("the patch is damaged")?)?)?;
    list.check(app)?;
    for (index, entry) in list.entries.iter().enumerate() {
        let Entry { kind, before, after, apk, name } = entry;
        if !app.apks().any(|a| a == apk) { return Err(format!("the patch needs {apk}, which this app does not have").into()); }
        let old = match changes.get_mut(apk).and_then(|c| c.remove(name)) { Some(changed) => changed, None => member(&mut open(&apks.join(apk))?, name)? };
        if old.as_deref().map(hash).unwrap_or_default() != *before { return Err(format!("{apk}/{name} is not the file that the patch was made for. Another patch may have changed it").into()); }
        let new = if *kind == Kind::Remove { None } else {
            let new = combine(old.as_deref().unwrap_or_default(), patch.by_name(&format!("data/{index}"))?)?;
            if hash(&new) != *after { return Err(format!("the patch is damaged at {apk}/{name}").into()); }
            Some(new)
        };
        changes.entry(apk.clone()).or_default().insert(name.clone(), new);
    }
    Ok(())
}

/// Unity copies some of a game's files into the save, and uses the copies until
/// this file changes. Without that a patch would come too late, or never leave.
fn refresh(apks: &Path, patches: &[PathBuf], changes: &mut Changes) -> Result<()> {
    const GUID: &str = "assets/bin/Data/unity_app_guid";
    let base = changes.entry("base.apk".into()).or_default();
    let old = match base.get(GUID) { Some(changed) => changed.clone(), None => member(&mut open(&apks.join("base.apk"))?, GUID)? };
    let Some(old) = old else { return Ok(()) };
    let id = hash(&[&old, identity(patches)?.as_bytes()].concat());
    base.insert(GUID.into(), Some(format!("{}-{}-{}-{}-{}", &id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..32]).into()));
    Ok(())
}

/// Write an APK again with some of its files changed.
fn rebuild(from: &Path, to: &Path, mut changes: BTreeMap<String, Option<Vec<u8>>>) -> Result<()> {
    let mut apk = open(from)?;
    let mut out = ZipWriter::new(io::BufWriter::new(fs::File::create_new(to)?));
    for index in 0..apk.len() {
        let file = apk.by_index_raw(index)?;
        if signature(file.name()) { continue; }
        match changes.remove(file.name()) {
            None => out.raw_copy_file(file)?,
            Some(None) => {}
            Some(Some(data)) => {
                // Files that were not compressed are read in place.
                out.start_file(file.name(), SimpleFileOptions::default().compression_method(file.compression()))?;
                out.write_all(&data)?;
            }
        }
    }
    for (name, data) in changes {
        let Some(data) = data else { continue };
        out.start_file(name, SimpleFileOptions::default().compression_method(CompressionMethod::Deflated))?;
        out.write_all(&data)?;
    }
    out.finish()?.flush()?;
    if fs::metadata(to)?.len() > LARGEST_APK { return Err("the patched app is too large".into()); }
    Ok(())
}

/// Sign the APKs in a folder with a new key, and say which.
fn sign(runtime: &Path, app: &App, folder: &Path) -> Result<String> {
    let key = folder.join("key");
    let java = |program: &str| {
        let mut command = offline(&[(&runtime.join("jre"), "/jre"), (&runtime.join("java"), "/java")]);
        command.arg("--bind").arg(folder).args(["/apks", "--chdir", "/apks"]).arg(program);
        command
    };
    let signed = (|| {
        output(java("/jre/bin/keytool").args(["-genkeypair", "-keystore", "key", "-storetype", "PKCS12", "-storepass", "droidbridge", "-alias", "patched", "-keyalg", "RSA", "-keysize", "2048",
            "-validity", "36500", "-dname", "CN=Patched by DroidBridge"]))?;
        for apk in app.apks() {
            // Splits often do not say which Android they need, so they need the old signature too,
            // under the name that it always has in app bundles.
            output(java("/jre/bin/java").args(["-XX:+UseSerialGC", "-Xmx512m", "-jar", "/java/apksigner.jar", "sign", "--ks", "key", "--ks-pass", "pass:droidbridge",
                "--min-sdk-version", "1", "--v1-signing-enabled", "true", "--v1-signer-name", "BNDLTOOL", "--v2-signing-enabled", "true", "--v3-signing-enabled", "true", "--v4-signing-enabled", "false", apk]))?;
        }
        super::prepare::signer(runtime, &folder.join("base.apk"), "the patched app")
    })();
    let _ = fs::remove_file(&key);
    signed
}

/// Apply patches, in this order, to the APKs that `unpack` made. The result, in
/// the new folder `out`, is like what `unpack` makes.
pub fn apply(runtime: &Path, apks: &Path, patches: &[PathBuf], out: &Path) -> Result<()> {
    let mut app = App::read(apks)?;
    if out.exists() { return Err(format!("{} exists already", out.display()).into()); }
    let mut changes = Changes::new();
    for patch in patches { read(apks, &app, patch, &mut changes).map_err(|e| format!("{}: {e}", patch.display()))?; }
    refresh(apks, patches, &mut changes)?;
    super::private_dir(out)?;
    let made = (|| {
        for apk in app.apks() {
            // Every part needs the same signature, so the others are copied and signed too.
            match changes.remove(apk) { Some(changes) => rebuild(&apks.join(apk), &out.join(apk), changes)?, None => { fs::copy(apks.join(apk), out.join(apk))?; } }
        }
        app.signer = sign(runtime, &app, out)?;
        Ok(fs::write(out.join("app"), app.text())?)
    })();
    if made.is_err() { let _ = fs::remove_dir_all(out); }
    made
}

/// Tells patches with these contents apart from others.
pub fn identity(patches: &[PathBuf]) -> Result<String> {
    let mut sum = Sha256::new();
    for patch in patches { sum.update(hash(&fs::read(patch)?)); }
    Ok(format!("{:x}", sum.finalize())[..16].into())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);
    impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
    fn folder(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("ddb-patch-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("apks")).unwrap();
        Folder(path)
    }
    fn app(folder: &Path, code: u64, files: &[(&str, &[u8])]) {
        let mut apk = ZipWriter::new(fs::File::create(folder.join("apks/base.apk")).unwrap());
        for (name, data) in files { apk.start_file(*name, SimpleFileOptions::default()).unwrap(); apk.write_all(data).unwrap(); }
        apk.finish().unwrap();
        fs::write(folder.join("apks/app"), format!("package=a.b\nversion_code={code}\nversion=1.{code}\nsigner=aa\n")).unwrap();
    }
    /// A patch from the app in the folder to these files.
    fn patch(folder: &Path, name: &str, write: &[(&str, &[u8])], remove: &[&str]) -> PathBuf {
        let (work, out) = (folder.join(name), folder.join(format!("{name}.patch")));
        extract(&folder.join("apks"), &work).unwrap();
        for (file, data) in write { let to = work.join("base.apk").join(file); fs::create_dir_all(to.parent().unwrap()).unwrap(); fs::write(to, data).unwrap(); }
        for file in remove { fs::remove_file(work.join("base.apk").join(file)).unwrap(); }
        create(&folder.join("apks"), &work, &out).unwrap();
        out
    }
    fn apply_all(folder: &Path, patches: &[&PathBuf]) -> Result<Changes> {
        let (apks, mut changes) = (folder.join("apks"), Changes::new());
        for p in patches { read(&apks, &App::read(&apks)?, p, &mut changes)?; }
        Ok(changes)
    }

    #[test]
    fn a_patch_makes_the_same_files_and_holds_only_the_difference() {
        let folder = folder("whole");
        let mut x = 1u32;
        let old: Vec<u8> = (0..400_000).map(|_| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x as u8 }).collect();
        let mut new = old.clone();
        new[200_000] ^= 1;
        new.splice(100..100, *b"more");
        app(&folder.0, 1, &[("classes.dex", b"java"), ("lib/arm64-v8a/liba.so", &old), ("res/x.png", b"picture"), ("META-INF/A.RSA", b"signature")]);
        let patch = patch(&folder.0, "p", &[("lib/arm64-v8a/liba.so", &new), ("assets/new file.txt", b"")], &["res/x.png"]);
        assert!(fs::metadata(&patch).unwrap().len() < 2000);
        let mut changes = apply_all(&folder.0, &[&patch]).unwrap();
        let to = folder.0.join("new.apk");
        rebuild(&folder.0.join("apks/base.apk"), &to, changes.remove("base.apk").unwrap()).unwrap();
        let mut apk = open(&to).unwrap();
        assert_eq!(apk.file_names().collect::<BTreeSet<_>>(), BTreeSet::from(["classes.dex", "lib/arm64-v8a/liba.so", "assets/new file.txt"]));
        assert_eq!(member(&mut apk, "lib/arm64-v8a/liba.so").unwrap().unwrap(), new);
        assert_eq!(member(&mut apk, "classes.dex").unwrap().unwrap(), b"java");
        // Not to another version, nor to the same one with another file.
        app(&folder.0, 2, &[("lib/arm64-v8a/liba.so", &old), ("res/x.png", b"picture")]);
        assert!(apply_all(&folder.0, &[&patch]).err().unwrap().to_string().contains("version 1.1"));
        app(&folder.0, 1, &[("lib/arm64-v8a/liba.so", &new), ("res/x.png", b"picture")]);
        assert!(apply_all(&folder.0, &[&patch]).err().unwrap().to_string().contains("not the file"));
    }

    #[test]
    fn patches_combine_unless_they_change_the_same_file() {
        let folder = folder("many");
        app(&folder.0, 1, &[("a", b"1"), ("b", b"1")]);
        let (a, b, other) = (patch(&folder.0, "a", &[("a", b"2")], &[]), patch(&folder.0, "b", &[("b", b"2")], &[]), patch(&folder.0, "c", &[("a", b"3")], &[]));
        assert_eq!(apply_all(&folder.0, &[&a, &b]).unwrap()["base.apk"].len(), 2);
        assert!(apply_all(&folder.0, &[&a, &other]).is_err());
        assert_ne!(identity(&[a.clone(), b.clone()]).unwrap(), identity(&[b, a]).unwrap());
    }

    #[test]
    fn unity_games_get_another_id_with_each_patch() {
        let folder = folder("unity");
        let guid = b"01234567-89ab-cdef-0123-456789abcdef";
        app(&folder.0, 1, &[("a", b"1"), ("assets/bin/Data/unity_app_guid", guid)]);
        let ids: Vec<_> = ["a", "b"].iter().map(|n| {
            let (patches, mut changes) = ([patch(&folder.0, n, &[("a", n.as_bytes())], &[])], Changes::new());
            refresh(&folder.0.join("apks"), &patches, &mut changes).unwrap();
            changes["base.apk"]["assets/bin/Data/unity_app_guid"].clone().unwrap()
        }).collect();
        assert!(ids[0] != ids[1] && ids.iter().all(|i| i.len() == guid.len() && i != guid));
        // Other apps have no such file and get none.
        app(&folder.0, 1, &[("a", b"1")]);
        let mut changes = Changes::new();
        refresh(&folder.0.join("apks"), &[], &mut changes).unwrap();
        assert!(changes["base.apk"].is_empty());
    }

    #[test]
    fn bad_patches_are_refused() {
        let head = "format=1\npackage=a.b\nversion_code=1\nversion=1\nsigner=aa\n";
        let sum = "0".repeat(64);
        let good = format!("{head}change {sum} {sum} base.apk/a b\nadd {sum} base.apk/c\nremove {sum} base.apk/d\n");
        assert_eq!(List::parse(&good).unwrap().text(), good);
        for path in ["base.apk/../x", "base.apk//x", "../x", "base.apk", "base.apk/./x", "base.apk/META-INF/A.SF", "/x/y"] { assert!(List::parse(&format!("{head}add {sum} {path}\n")).is_err(), "{path}"); }
        for line in [format!("add {sum} base.apk/a\nadd {sum} base.apk/a"), "add 00 base.apk/a".into(), format!("change {sum} base.apk/a"), "other x".into()] { assert!(List::parse(&format!("{head}{line}\n")).is_err(), "{line}"); }
        assert!(List::parse(&good.replace("format=1", "format=2")).is_err());
        assert!(combine(b"old", &b"not a difference"[..]).is_err());
    }
}
