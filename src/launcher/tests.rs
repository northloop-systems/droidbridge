use super::*;

#[test]
fn options_are_checked() {
    let parse = |words: &[&str]| options(words.iter().map(|w| w.to_string()));
    let good = parse(&["--size", "800x600", "--host", "a.example", "--host", "b.example", "--option", "x"]).unwrap();
    assert_eq!((good.size, good.hosts.len(), good.options.len()), ((800, 600), 2, 1));
    for bad in [&["--size", "9x9"][..], &["--host", "a b"], &["--option", "../x"], &["--host"], &["--nothing", "x"]] { assert!(parse(bad).is_err()); }
}

#[test]
fn a_patch_is_known_by_its_content() {
    let folder = tempfile::tempdir().unwrap();
    let file = |name: &str, data: &[u8]| { let path = folder.path().join(name); fs::write(&path, data).unwrap(); path.to_str().unwrap().to_string() };
    let (library, files, other) = (file("a", b"\x7fELF1"), file("b", b"PK\x03\x04"), file("c", b"text"));
    let parse = |paths: &[&String]| options(paths.iter().flat_map(|p| ["--patch".to_string(), p.to_string()]));
    let good = parse(&[&files, &library, &files]).unwrap();
    assert!(good.patch.is_some() && good.files.len() == 2);
    assert!(parse(&[&library, &library]).err().unwrap().to_string().contains("only one patch"));
    assert!(parse(&[&other]).err().unwrap().to_string().contains("is not a patch"));
}
