//! Runs an app that uses AAudio, with the pipe over which its sound goes out.
use std::{fs, io::{Read}, path::Path, process::{Command, Output, Stdio}, thread::sleep, time::{Duration, Instant}};

/// What arrived in one piece: rate, channels and samples.
type Part = (u32, u32, Vec<u8>);

/// Runs a part of the app, with or without the pipe.
fn app(part: &str, sound: bool) -> (String, Vec<Part>) {
    let folder = tempfile::tempdir().unwrap();
    let live = folder.path().join("live");
    fs::create_dir(&live).unwrap();
    let mut command = Command::new("bwrap");
    command.args(["--unshare-all", "--die-with-parent", "--dev", "/dev"]);
    for folder in ["/usr", "/lib", "/lib64"] {
        match fs::read_link(folder) { Ok(to) => { command.arg("--symlink").arg(to).arg(folder); } Err(_) => { command.args(["--ro-bind", folder, folder]); } }
    }
    command.arg("--ro-bind").arg(&live).args(["/ddb-live", "--ro-bind", env!("CARGO_BIN_EXE_aaudio-app"), "/app", "/app", part]).stdout(Stdio::piped()).stderr(Stdio::piped());
    if !sound { return (text(&command.output().unwrap()), Vec::new()); }
    let path = live.join("audio");
    assert!(Command::new("mkfifo").arg(&path).status().unwrap().success());
    let mut pipe = open(&path);
    let mut child = command.spawn().unwrap();
    let (mut output, mut seen) = (child.stdout.take().unwrap(), String::new());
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
fn an_app_is_asked_until_it_has_no_more() {
    let (seen, parts) = app("callback", true);
    assert_eq!(seen, "2 240\n10 after 10 calls, 2400 frames\n");
    let expected = (1..=10).map(|call| (48000, 2, ((call as f32 / 100. * 32768.) as i16).to_le_bytes().repeat(480))).collect::<Vec<_>>();
    assert_eq!(parts, expected);
}

#[test]
fn an_app_can_hand_over_its_samples() {
    let (_, parts) = app("written", true);
    for (rate, channels, count) in [(8000, 1, 1), (44100, 2, 24690), (192_000, 8, 5600)] {
        let sound: Vec<u8> = parts.iter().filter(|part| part.0 == rate).flat_map(|part| { assert_eq!((part.1, part.2.len() % (2 * channels as usize)), (channels, 0)); part.2.clone() }).collect();
        assert!(sound == (0..count).flat_map(|i| (i as i16).to_le_bytes()).collect::<Vec<_>>(), "{rate}: {}", sound.len());
    }
    let floats: Vec<i16> = parts.last().unwrap().2.chunks(2).map(|two| i16::from_le_bytes([two[0], two[1]])).collect();
    assert_eq!(floats, [0, 16384, -16384, 32767, -32768, 32767, -32768, 0]);
}

#[test]
fn a_stream_plays_only_while_it_should() { assert_eq!(app("control", true).0, "done\n"); }

#[test]
fn a_stream_may_end_in_its_own_callback() { assert_eq!(app("from-callback", true).0, "done\n"); }

#[test]
fn an_app_may_leave_the_choice_to_the_library() {
    assert_eq!(app("defaults", true).0, "48000 Hz, 2 channels (2, 3), format 1\n12 mode, 14 usage, 4 content, 1 shared, 0 direction\n960 of 3840, 480 at once, 0 lost\n480 1000 3840\n");
}

#[test]
fn what_is_not_supported_is_refused() {
    assert_eq!(app("refusals", true).0, "all refused\n");
    // Without anything that plays sound there is no stream.
    assert_eq!(app("refusals", false).0, "no player: -881\n");
}
