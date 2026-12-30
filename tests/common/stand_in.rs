//! Plays the programs around `droidbridge` in tests/launcher.rs: Java, aapt2, the
//! window and the bridge. Which one it is depends on the name it is started by,
//! and STAND_IN and STAND_IN_WINDOW say how the last two behave.
#![allow(clippy::unwrap_used)]
use std::{env, fs, io::{Read, Write}, os::unix::fs::FileExt, path::{Path, PathBuf}, process::{exit, Command}, thread::sleep, time::Duration};

fn member(apk: &Path, name: &str) -> Vec<u8> {
    let mut data = Vec::new();
    let mut apk = zip::ZipArchive::new(fs::File::open(apk).unwrap()).unwrap();
    match apk.by_name(name) {
        Ok(mut file) => { file.read_to_end(&mut data).unwrap(); }
        Err(_) => { eprintln!("no {name}"); exit(1) }
    }
    data
}

fn java(args: &[String]) {
    let at = |word: &str| args.iter().position(|a| a == word);
    if let Some(at) = at("ApkSign") {
        if args[at + 1] == "sign" {
            for apk in &args[at + 5..] { fs::write(Path::new(apk).with_extension("signed"), "").unwrap(); }
        } else {
            let apk = PathBuf::from(&args[at + 2]);
            if apk.with_extension("signed").exists() { println!("{}", "b".repeat(64)); } else { std::io::stdout().write_all(&member(&apk, "signer")).unwrap(); }
        }
    } else if at("-jar").is_some() {
        fs::write("/out/guest.jar", member(Path::new("/input/base.apk"), "guest.jar")).unwrap();
    } else if at("StageInstalledNative").is_some() {
        let at = args.iter().position(|a| a.ends_with(".apkm")).unwrap();
        let guest = Path::new(&args[at + 4]);
        for name in args.iter().filter_map(|a| a.strip_prefix("--dynamic-module=")).chain([args[at + 3].as_str()]) { fs::write(guest.join(name), name).unwrap(); }
        println!("DDB runtime dependency: {}", env::var("STAND_IN").unwrap_or("liblog.so".into()));
    } else if at("ddb.runtime.InstalledLauncher").is_some() {
        meet(args);
    } else if at("SignedAssetService").is_some() {
        if env::var("STAND_IN").is_ok_and(|m| m == "no-service") { eprintln!("Caused by: a bad signature"); exit(1); }
        pipes();
        println!("DDB signed asset service ready");
        let _ = std::io::stdin().read_to_end(&mut Vec::new());
    }
}

/// The app's Java, when it meets the other side in a file in memory.
fn meet(args: &[String]) {
    const AT: u64 = 1 << 48;
    eprintln!("Java: {}", args.join(" "));
    for fd in 3..5 { assert!(fs::read_link(format!("/proc/self/fd/{fd}")).unwrap().to_str().unwrap().starts_with("pipe:")); }
    let memory = fs::File::options().read(true).write(true).open("/proc/self/fd/5").unwrap();
    fs::write("/data/user/from-java", "").unwrap();
    // Clicks and keys come from here, and sound goes there.
    for name in ["input", "audio"] { assert!(fs::metadata(format!("/ddb-live/{name}")).is_ok(), "{name}"); }
    assert!(fs::write("/ddb-live/closed", "").is_err() && fs::read("/proc/misc").is_err());
    let how = fs::read_to_string("/input/how").unwrap_or_default();
    if how == "app-fails" { memory.write_all_at(b"fail\0", AT + 8192).unwrap(); }
    memory.write_all_at(b"java\0", AT).unwrap();
    let mut word = [0; 4];
    while &word != b"app\0" { memory.read_exact_at(&mut word, AT + 4096).unwrap(); sleep(Duration::from_millis(1)); }
    eprintln!("Java heard from the app");
    match how.as_str() { "crash" => exit(1), "app-fails" => sleep(Duration::from_secs(60)), _ => {} }
}

/// The four channels must be there, and nothing else.
fn pipes() {
    for fd in 3..7 { assert!(fs::read_link(format!("/proc/self/fd/{fd}")).unwrap().to_str().unwrap().starts_with("pipe:")); }
    // The eighth is the folder that this reads. Whatever started the tests may have left more open.
    let others: usize = env::var("ALREADY_OPEN").unwrap().parse().unwrap();
    assert_eq!(fs::read_dir("/proc/self/fd").unwrap().count(), 8 + others);
}

fn block(rate: u32, channels: u32, samples: &[u8]) -> Vec<u8> {
    [&rate.to_le_bytes()[..], &channels.to_le_bytes(), &(samples.len() as u32).to_le_bytes(), samples].concat()
}

fn supervisor(args: &[String]) {
    pipes();
    let live = env::current_dir().unwrap().join("live");
    eprintln!("bridge: {}", args.join(" "));
    let write = |name: &str, data: &[u8]| fs::File::options().write(true).open(live.join(name)).unwrap().write_all(data).unwrap();
    let wait = |ms| sleep(Duration::from_millis(ms));
    match env::var("STAND_IN").unwrap_or_default().as_str() {
        "crash" => { eprintln!("Exception in thread \"main\" java.lang.Error\nCaused by: a missing thing"); exit(1); }
        "exception" => { eprintln!("Exception in thread \"main\" java.lang.Error: only this"); exit(1); }
        "patch" => { eprintln!("patch: {:?}", fs::read(live.join("patch.so")).unwrap()); assert!(live.join("option-fast").exists()); write("output", b"hello from the patch\n"); wait(300); }
        "files" => {
            for name in ["google", "../hosts"] { eprintln!("{name}: {}", fs::read_to_string(live.join(name)).unwrap()); }
            fs::write(live.parent().unwrap().join("seen"), "").unwrap();
            for _ in 0..100 { if fs::read(live.join("google")).unwrap() == b"second" { eprintln!("google: second"); return; } wait(20); }
        }
        "sound" => {
            let sound = |times| for _ in 0..times { write("audio", &block(48000, 2, &[0x10; 9600])); wait(50); };
            sound(4);
            fs::write(live.join("volume-up"), "").unwrap();
            sound(4);
            fs::write(live.join("volume-down"), "").unwrap();
            fs::write(live.join("pick-audio"), "").unwrap();
            sound(20);
        }
        "noise" => { write("audio", &[0xff; 64]); wait(300); }
        "children" => {
            let mut child = Command::new("sleep").arg("60").spawn().unwrap();
            eprintln!("child: {}", child.id());
            child.wait().unwrap();
        }
        "stay" => {
            for _ in 0..1000 { if live.join("closed").exists() { break; } wait(20); }
            eprintln!("Caused by: the window is gone");
            exit(1);
        }
        "late" => { wait(1000); }
        _ => {}
    }
}

fn main() {
    let name = env::args().next().unwrap();
    let args: Vec<String> = env::args().skip(1).collect();
    match Path::new(&name).file_name().unwrap().to_str().unwrap() {
        "java" => java(&args),
        "keytool" => fs::write("key", "").unwrap(),
        "aapt2" => if args[1] == "xmltree" { std::io::stdout().write_all(&member(Path::new(&args[2]), "dump")).unwrap(); } else { println!("resources"); },
        "supervisor" => supervisor(&args),
        "viewer" => {
            assert_eq!((args[0].as_str(), args[1].as_str()), ("--live", "/mnt/live"));
            println!("window: {}", args[2..].join(" "));
            match env::var("STAND_IN_WINDOW").unwrap_or_default().as_str() {
                "close" => { sleep(Duration::from_millis(300)); fs::write("/mnt/live/closed", "").unwrap(); }
                "fail" => { sleep(Duration::from_millis(300)); eprintln!("no display"); exit(1); }
                "crash" => { sleep(Duration::from_millis(300)); exit(139); }
                _ => sleep(Duration::from_secs(60)),
            }
        }
        other => panic!("unknown part {other}"),
    }
}
