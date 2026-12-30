//! Runs an app that uses OpenSL ES, with the pipe over which its sound goes out.
use std::{fs, io::{BufRead, BufReader, Read}, path::Path, process::{Command, Output, Stdio}, thread::sleep, time::{Duration, Instant}};

/// What arrived in one piece: rate, channels and samples.
type Part = (u32, u32, Vec<u8>);

/// Runs a part of the app, whose sound is taken once it has said this. Without that there is no pipe.
fn app(part: &str, after: Option<&str>) -> (String, Vec<Part>) {
    let folder = tempfile::tempdir().unwrap();
    let live = folder.path().join("live");
    fs::create_dir(&live).unwrap();
    let mut command = Command::new("bwrap");
    command.args(["--unshare-all", "--die-with-parent", "--dev", "/dev"]);
    for folder in ["/usr", "/lib", "/lib64"] {
        match fs::read_link(folder) { Ok(to) => { command.arg("--symlink").arg(to).arg(folder); } Err(_) => { command.args(["--ro-bind", folder, folder]); } }
    }
    command.arg("--ro-bind").arg(&live).args(["/ddb-live", "--ro-bind", env!("CARGO_BIN_EXE_sound-app"), "/app", "/app", part]).stdout(Stdio::piped()).stderr(Stdio::piped());
    let Some(after) = after else { return (text(&command.output().unwrap()), Vec::new()); };
    let path = live.join("audio");
    assert!(Command::new("mkfifo").arg(&path).status().unwrap().success());
    let mut pipe = open(&path);
    let mut child = command.spawn().unwrap();
    let (mut output, mut seen) = (BufReader::new(child.stdout.take().unwrap()), String::new());
    while !after.is_empty() && seen.lines().last() != Some(after) { assert_ne!(output.read_line(&mut seen).unwrap(), 0, "{seen}"); }
    let (mut data, mut buffer, end) = (Vec::new(), [0; 1 << 16], Instant::now() + Duration::from_secs(30));
    loop {
        let ended = child.try_wait().unwrap().is_some();
        match pipe.read(&mut buffer) { Ok(count @ 1..) => data.extend_from_slice(&buffer[..count]), _ if ended => break, _ => sleep(Duration::from_millis(1)) }
        assert!(Instant::now() < end, "the app does not end");
    }
    output.read_to_string(&mut seen).unwrap();
    text(&child.wait_with_output().unwrap());
    (seen, split(&data))
}
fn open(path: &Path) -> fs::File {
    use std::os::unix::fs::OpenOptionsExt;
    const NONBLOCK: i32 = 0o4000;
    fs::File::options().read(true).write(true).custom_flags(NONBLOCK).open(path).unwrap()
}
fn text(output: &Output) -> String {
    assert!(output.status.success(), "{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout.clone()).unwrap()
}
fn split(mut data: &[u8]) -> Vec<Part> {
    let mut parts = Vec::new();
    while !data.is_empty() {
        let [rate, channels, size] = [0, 4, 8].map(|at| u32::from_le_bytes(data[at..at + 4].try_into().unwrap()));
        parts.push((rate, channels, data[12..12 + size as usize].to_vec()));
        data = &data[12 + size as usize..];
    }
    parts
}

#[test]
fn buffers_play_in_order_and_each_asks_for_the_next() {
    let (seen, parts) = app("long", Some(""));
    assert_eq!(seen, "(0, 60) 600 ms\n");
    assert_eq!(parts, (0..60).map(|i| (48000, 2, vec![i; 1920])).collect::<Vec<_>>());
}

#[test]
fn any_usual_format_and_size() {
    let (_, parts) = app("formats", Some(""));
    for (rate, channels, size) in [(8000, 1, 2), (44100, 2, 100_000), (192_000, 1, 4086)] {
        let sound: Vec<u8> = parts.iter().filter(|part| part.0 == rate).flat_map(|part| { assert_eq!(part.1, channels); part.2.clone() }).collect();
        assert!(sound == (0..size).map(|i| i as u8).collect::<Vec<_>>(), "{rate}: {}", sound.len());
    }
}

#[test]
fn an_app_can_pause_stop_and_clear() {
    let (seen, parts) = app("control", Some("now"));
    // The buffer that plays counts until it is done.
    assert_eq!(seen, "playing (2, 0)\npaused (2, 0)\nstopped (2, 0) 0 ms\ncleared (0, 0), 0 calls\nnow\nagain (0, 1), 1 calls\ngone 1 (1, 0)\n");
    assert!(parts.iter().any(|part| part.2 == [4; 4]) && !parts.iter().any(|part| part.2[0] == 2));
}

#[test]
fn an_app_says_how_loud_it_is() {
    let (seen, parts) = app("loudness", Some(""));
    assert_eq!(seen, "done\n");
    let heard: Vec<i16> = parts.iter().map(|part| i16::from_le_bytes([part.2[0], part.2[1]])).collect();
    assert_eq!(heard, [10000, 5011, 944, 0, 0, 0]);
}

#[test]
fn a_player_may_end_in_its_own_callback() { assert_eq!(app("from-callback", Some("")).0, "done\n"); }

#[test]
fn what_is_not_supported_is_refused() {
    assert_eq!(app("refusals", Some("")).0, "all refused\n");
    // Without anything that plays sound there is no player.
    assert_eq!(app("refusals", None).0, "no player: 6\n");
}
