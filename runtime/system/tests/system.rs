#![allow(clippy::unwrap_used)]
use ddb_system::{default_variable, exists, sleep, spawn, thread, uptime, Block, File, Library, Mutex, Once, Writer};
use std::{ffi::{CStr, CString}, fmt::Write, os::unix::ffi::OsStrExt, path::PathBuf, process::Command, sync::atomic::{AtomicI32, Ordering}};

struct Folder(tempfile::TempDir);
impl Folder {
    fn new() -> Self { Self(tempfile::tempdir().unwrap()) }
    fn at(&self, name: &str) -> PathBuf { self.0.path().join(name) }
    fn path(&self, name: &str) -> CString { CString::new(self.at(name).as_os_str().as_bytes()).unwrap() }
}

#[test]
fn files_are_written_and_read() {
    let folder = Folder::new();
    let path = folder.path("file");
    assert!(File::open(&path).is_none() && !exists(&path));
    assert!(File::create(&folder.path("none/file")).is_none());
    assert!(File::create(&path).unwrap().write_all(b"some text"));
    assert!(exists(&path));
    let file = File::open(&path).unwrap();
    let mut some = [0; 4];
    assert_eq!((file.read(&mut some), &some), (Some(4), b"some"));
    let mut rest = [0; 100];
    assert_eq!((file.read_all(&mut rest), &rest[..5]), (5, &b" text"[..]));
    assert!(file.write(b"x").is_none() && !file.write_all(b"x"));
    let mut few = [0; 3];
    assert_eq!(File::open(&path).unwrap().read_all(&mut few), 3);
    // Creating it again empties it.
    drop(File::create(&path));
    assert_eq!(std::fs::read(folder.at("file")).unwrap(), b"");
    let mode = std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(folder.at("file")).unwrap().permissions());
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn files_are_closed() {
    let folder = Folder::new();
    drop(File::create(&folder.path("file")));
    // More than a process can have open at once.
    for _ in 0..100_000 { File::open(&folder.path("file")).unwrap(); }
}

#[test]
fn pipes_never_block() {
    let folder = Folder::new();
    assert!(Command::new("mkfifo").arg(folder.at("pipe")).status().unwrap().success());
    let pipe = File::pipe(&folder.path("pipe")).unwrap();
    let mut buffer = [0; 1 << 17];
    assert_eq!((pipe.read(&mut buffer), pipe.waiting()), (None, Some(0)));
    let start = uptime();
    pipe.wait(20);
    assert!(uptime() - start >= 19_000_000);
    assert!(pipe.write_all(b"hello"));
    pipe.wait(10_000);
    assert_eq!((pipe.waiting(), pipe.read(&mut buffer)), (Some(5), Some(5)));
    assert!(uptime() - start < 5_000_000_000);
    assert!(!pipe.write_all(&buffer), "more than fits");
    drop(File::create(&folder.path("file")).unwrap());
    assert_eq!(File::open(c"/dev/null").unwrap().waiting(), None, "not a pipe");
}

#[test]
fn text_is_formatted() {
    let folder = Folder::new();
    let file = File::create(&folder.path("file")).unwrap();
    let mut to = Writer::new(&file);
    write!(to, "{} {:.2} ", 5, 1.5).unwrap();
    let long = "é".repeat(5000);
    to.write_str(&long).unwrap();
    drop(to);
    assert_eq!(std::fs::read_to_string(folder.at("file")).unwrap(), format!("5 1.50 {long}"));
    let closed = File::open(&folder.path("file")).unwrap();
    assert!(Writer::new(&closed).write_str(&long).is_err());
}

#[test]
fn time_passes() {
    let start = uptime();
    sleep(20_000_000);
    sleep(-5);
    assert!((20_000_000..5_000_000_000).contains(&(uptime() - start)));
}

#[test]
fn libraries_have_symbols() {
    // SAFETY: This is the system's own C library.
    let library = unsafe { Library::open(c"libc.so.6") }.unwrap();
    assert!(library.symbol(c"read").is_some() && library.symbol(c"no such thing").is_none());
    // SAFETY: There is no such library.
    assert!(unsafe { Library::open(c"libnone.so") }.is_none());
}

#[test]
fn blocks_start_empty() {
    let mut block = Block::<u16>::new(1000).unwrap();
    assert!(block.len() == 1000 && block.iter().all(|v| *v == 0));
    block[999] = 7;
    let start = block.leak();
    // SAFETY: The block has 1000 values and is not freed yet.
    assert_eq!(unsafe { std::slice::from_raw_parts(start, 1000) }[999], 7);
    // SAFETY: It is not used after this.
    unsafe { ddb_system::free(start) };
    assert!(Block::<u8>::new(0).unwrap().is_empty());
    assert!(Block::<u16>::new(usize::MAX).is_none() && Block::<u8>::new(1 << 60).is_none());
}

#[test]
fn threads_share_a_value() {
    static SUM: Mutex<(u64, u64)> = Mutex::new((0, 0));
    static OTHER: AtomicI32 = AtomicI32::new(0);
    let threads: Vec<_> = (0..8).map(|_| spawn(|| {
        OTHER.store(thread(), Ordering::Relaxed);
        for _ in 0..10_000 { let mut sum = SUM.lock(); sum.0 += 1; assert_eq!(sum.0, sum.1 + 1); sum.1 += 1; }
    }).unwrap()).collect();
    for thread in threads { thread.join(); }
    assert_eq!(*SUM.lock(), (80_000, 80_000));
    assert!(OTHER.load(Ordering::Relaxed) != thread());
}

#[test]
fn a_variable_is_set_once() {
    let name: &CStr = c"DDB_SYSTEM_TEST";
    // SAFETY: No other test sets a variable.
    let set = |name, value| unsafe { default_variable(name, value) };
    assert!(set(name, c"one") && set(name, c"two") && !set(c"a=b", c""));
    assert_eq!(std::env::var("DDB_SYSTEM_TEST").unwrap(), "one");
}

#[test]
fn programs_end_at_once() {
    // The test starts itself again, with one of the two ways to end.
    match std::env::var("DDB_SYSTEM_END").as_deref() { Ok("exit") => ddb_system::exit(87), Ok(_) => ddb_system::abort(), Err(_) => {} }
    let end = |how| Command::new(std::env::current_exe().unwrap()).args(["programs_end_at_once", "--exact"]).env("DDB_SYSTEM_END", how).output().unwrap().status;
    assert_eq!(end("exit").code(), Some(87));
    assert_eq!(std::os::unix::process::ExitStatusExt::signal(&end("abort")), Some(6));
}

#[test]
fn a_value_is_made_once() {
    static VALUE: Once<i32> = Once::new();
    static MADE: AtomicI32 = AtomicI32::new(0);
    assert!(VALUE.get().is_none() && VALUE.get_or(|| None).is_none());
    let threads: Vec<_> = (0..8).map(|_| spawn(|| {
        let value = VALUE.get_or(|| { sleep(5_000_000); Some(MADE.fetch_add(1, Ordering::Relaxed) + 7) });
        assert_eq!(value, Some(&7));
    }).unwrap()).collect();
    for thread in threads { thread.join(); }
    assert_eq!((VALUE.get(), MADE.load(Ordering::Relaxed)), (Some(&7), 1));
}
