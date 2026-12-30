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

#[test]
fn an_app_gets_the_fast_cores() {
    let computer = |fast: Option<&str>, allowed: &str| {
        let root = tempfile::tempdir().unwrap();
        let save = |name: &str, text: &str| { let path = root.path().join(name); fs::create_dir_all(path.parent().unwrap()).unwrap(); fs::write(path, text).unwrap(); };
        if let Some(fast) = fast { save("sys/devices/cpu_core/cpus", &format!("{fast}\n")); }
        save("sys/devices/system/cpu/online", "0-31\n");
        save("proc/self/status", &format!("Name:\tx\nCpus_allowed:\tffff\nCpus_allowed_list:\t{allowed}\n"));
        run::fast_cores(root.path())
    };
    assert_eq!(computer(Some("0-15"), "0-31").as_deref(), Some("0-15"));
    assert_eq!(computer(Some("0,2,4-5"), "0-31").as_deref(), Some("0,2,4-5"));
    // Only one kind of core, too few fast ones, the user's own choice, and nonsense.
    for (fast, allowed) in [(None, "0-31"), (Some("0-2"), "0-31"), (Some("0-15"), "0-7"), (Some("x"), "0-31"), (Some("9-2"), "0-31"), (Some(""), "0-31")] { assert_eq!(computer(fast, allowed), None); }
}
