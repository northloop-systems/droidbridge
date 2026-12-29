use super::*;

fn folder() -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join("apks")).unwrap();
    folder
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
    let folder = folder();
    let mut x = 1u32;
    let old: Vec<u8> = (0..400_000).map(|_| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x as u8 }).collect();
    let mut new = old.clone();
    new[200_000] ^= 1;
    new.splice(100..100, *b"more");
    app(folder.path(), 1, &[("classes.dex", b"java"), ("lib/arm64-v8a/liba.so", &old), ("res/x.png", b"picture"), ("META-INF/A.RSA", b"signature")]);
    let patch = patch(folder.path(), "p", &[("lib/arm64-v8a/liba.so", &new), ("assets/new file.txt", b"")], &["res/x.png"]);
    assert!(fs::metadata(&patch).unwrap().len() < 2000);
    let mut changes = apply_all(folder.path(), &[&patch]).unwrap();
    let to = folder.path().join("new.apk");
    rebuild(&folder.path().join("apks/base.apk"), &to, changes.remove("base.apk").unwrap()).unwrap();
    let mut apk = open(&to).unwrap();
    assert_eq!(apk.file_names().collect::<BTreeSet<_>>(), BTreeSet::from(["classes.dex", "lib/arm64-v8a/liba.so", "assets/new file.txt"]));
    assert_eq!(member(&mut apk, "lib/arm64-v8a/liba.so").unwrap().unwrap(), new);
    assert_eq!(member(&mut apk, "classes.dex").unwrap().unwrap(), b"java");
    // Not to another version, nor to the same one with another file.
    app(folder.path(), 2, &[("lib/arm64-v8a/liba.so", &old), ("res/x.png", b"picture")]);
    assert!(apply_all(folder.path(), &[&patch]).err().unwrap().to_string().contains("version 1.1"));
    app(folder.path(), 1, &[("lib/arm64-v8a/liba.so", &new), ("res/x.png", b"picture")]);
    assert!(apply_all(folder.path(), &[&patch]).err().unwrap().to_string().contains("not the file"));
}

#[test]
fn patches_combine_unless_they_change_the_same_file() {
    let folder = folder();
    app(folder.path(), 1, &[("a", b"1"), ("b", b"1")]);
    let (a, b, other) = (patch(folder.path(), "a", &[("a", b"2")], &[]), patch(folder.path(), "b", &[("b", b"2")], &[]), patch(folder.path(), "c", &[("a", b"3")], &[]));
    assert_eq!(apply_all(folder.path(), &[&a, &b]).unwrap()["base.apk"].len(), 2);
    assert!(apply_all(folder.path(), &[&a, &other]).is_err());
    assert_ne!(identity(&[a.clone(), b.clone()]).unwrap(), identity(&[b, a]).unwrap());
}

#[test]
fn unity_games_get_another_id_with_each_patch() {
    let folder = folder();
    let guid = b"01234567-89ab-cdef-0123-456789abcdef";
    app(folder.path(), 1, &[("a", b"1"), ("assets/bin/Data/unity_app_guid", guid)]);
    let ids: Vec<_> = ["a", "b"].iter().map(|n| {
        let (patches, mut changes) = ([patch(folder.path(), n, &[("a", n.as_bytes())], &[])], Changes::new());
        refresh(&folder.path().join("apks"), &patches, &mut changes).unwrap();
        changes["base.apk"]["assets/bin/Data/unity_app_guid"].clone().unwrap()
    }).collect();
    assert!(ids[0] != ids[1] && ids.iter().all(|i| i.len() == guid.len() && i != guid));
    // Other apps have no such file and get none.
    app(folder.path(), 1, &[("a", b"1")]);
    let mut changes = Changes::new();
    refresh(&folder.path().join("apks"), &[], &mut changes).unwrap();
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

#[test]
fn damaged_patches_are_errors() {
    let folder = folder();
    let old = b"some text that stays ".repeat(20);
    app(folder.path(), 1, &[("a", &old), ("b", b"1")]);
    let new = [&old[..], b"and more"].concat();
    let good = fs::read(patch(folder.path(), "p", &[("a", &new), ("c", b"new")], &["b"])).unwrap();
    let bad = folder.path().join("bad");
    let mut random = common::Random(5);
    let mut worked = 0;
    for _ in 0..5_000 {
        fs::write(&bad, random.damage(&good)).unwrap();
        // If it still applies, the result is the right one.
        if let Ok(changes) = apply_all(folder.path(), &[&bad]) { worked += 1; for (name, data) in &changes["base.apk"] { assert_eq!(data.as_deref(), match name.as_str() { "a" => Some(&new[..]), "c" => Some(&b"new"[..]), _ => None }); } }
    }
    assert!(worked < 4_000, "{worked}");
    let mut other = List::parse(std::str::from_utf8(&member(&mut open(&folder.path().join("p.patch")).unwrap(), "patch").unwrap().unwrap()).unwrap()).unwrap();
    let app = App::read(&folder.path().join("apks")).unwrap();
    other.check(&app).unwrap();
    other.signer = "cc".into();
    assert!(other.check(&app).unwrap_err().to_string().contains("another maker"));
    other.package = "c.d".into();
    assert!(other.check(&app).unwrap_err().to_string().contains("is for c.d"));
}

#[test]
fn links_are_not_files() {
    let folder = folder();
    app(folder.path(), 1, &[("a", b"1")]);
    extract(&folder.path().join("apks"), &folder.path().join("w")).unwrap();
    std::os::unix::fs::symlink("/etc/passwd", folder.path().join("w/base.apk/link")).unwrap();
    assert!(create(&folder.path().join("apks"), &folder.path().join("w"), &folder.path().join("p")).unwrap_err().to_string().contains("not a plain file"));
    fs::remove_file(folder.path().join("w/base.apk/link")).unwrap();
    assert!(create(&folder.path().join("apks"), &folder.path().join("w"), &folder.path().join("p")).unwrap_err().to_string().contains("nothing in the folder was changed"));
    assert!(!folder.path().join("p.partial").exists());
}
