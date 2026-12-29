use super::*;

fn question() -> Question {
    Question { number: 3, title: "Terms".into(), buttons: vec!["Yes".into(), "No".into()], pieces: vec![("Read ".into(), String::new()), ("this".into(), "https://a.example/?a=1&b=2".into())] }
}

#[test]
fn reads_a_question() {
    assert_eq!(parse(b"").unwrap(), None);
    assert_eq!(parse(b"3\0Terms\x002\0Yes\0No\0Read \0\0this\0https://a.example/?a=1&b=2\0").unwrap(), Some(question()));
    assert_eq!(parse(b"1\0a\x1b\x07b\x001\0c\nd\0").unwrap(), Some(Question { number: 1, title: "ab".into(), buttons: vec!["c d".into()], pieces: vec![] }));
}

#[test]
fn refuses_what_is_no_question() {
    for wrong in [&b"1"[..], b"1\0", b"x\0a\x000\0", b"1\0a\x002\0one\0", b"1\0a\x0017\0", b"1\0a\x000\0text\0", b"\xff\0"] { assert!(parse(wrong).is_err(), "{wrong:?}"); }
}

#[test]
fn text_cannot_be_markup() {
    assert_eq!(markup(&question().pieces), "Read <a href=\"https://a.example/?a=1&amp;b=2\">this</a>");
    assert_eq!(markup(&[("<b>\\n&".into(), "file:///etc/passwd".into()), ("x".into(), "https://\"><".into()), (" \n".into(), "HTTP://b".into())]),
        "&lt;b&gt;\\\\n&amp;<a href=\"https://&quot;&gt;&lt;\">x</a>");
}

#[test]
fn asks_with_the_apps_name() {
    let arguments = |question: Question| command(&question, "App").get_args().skip(2).map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>();
    let all = arguments(question());
    assert_eq!((all[0].as_str(), all[4].as_str()), ("zenity", "--title=App: Terms"));
    assert_eq!(all[6..], ["--extra-button=Yes", "--extra-button=No"]);
    let empty = arguments(Question { number: 1, title: String::new(), buttons: vec![], pieces: vec![] });
    assert_eq!((empty[4].as_str(), empty[6].as_str()), ("--title=App", "--extra-button=OK"));
}

#[test]
fn knows_the_button() {
    for (said, at) in [("Yes\n", 0), ("No\n", 1), ("", -1), ("Other\n", -1)] { assert_eq!(pressed(&question(), said), at); }
}

#[test]
fn hands_over_the_answer() {
    let folder = tempfile::tempdir().unwrap();
    let mut dialogs = Dialogs::new(folder.path(), folder.path(), "App");
    dialogs.tend().unwrap();
    let window = tied("echo").arg("No").stdout(Stdio::piped()).spawn().unwrap();
    dialogs.shown = Some((question(), window));
    while dialogs.shown.is_some() { dialogs.tend().unwrap(); }
    assert_eq!(fs::read_to_string(folder.path().join("answer")).unwrap(), "3 1");
}

#[test]
fn takes_back_an_old_question() {
    let folder = tempfile::tempdir().unwrap();
    let mut dialogs = Dialogs::new(folder.path(), folder.path(), "App");
    dialogs.last = b"old".to_vec();
    dialogs.shown = Some((question(), Command::new("sleep").arg("60").spawn().unwrap()));
    dialogs.tend().unwrap();
    assert!(dialogs.shown.is_none());
    assert!(!folder.path().join("answer").exists());
}

#[test]
fn reads_no_other_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("question");
    let mut dialogs = Dialogs::new(folder.path(), folder.path(), "App");
    std::os::unix::fs::symlink("/etc/hostname", &path).unwrap();
    assert!(dialogs.tend().is_err());
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    assert!(dialogs.tend().is_err());
    fs::remove_dir(&path).unwrap();
    fs::write(&path, vec![b'a'; LONGEST as usize + 1]).unwrap();
    assert!(dialogs.tend().is_err());
}
