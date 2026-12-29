#![allow(clippy::unwrap_used)]
use ddb_system::{default_variable, exists, ignore_broken_pipes, is_open, pipe_number, poll, sleep, spawn, text, thread, uptime, Block, File, Library, Local, Mutex, Once, Poll, Text, Writer};
use std::{ffi::{CStr, CString}, fmt::Write, os::unix::ffi::OsStrExt, path::PathBuf, process::Command, sync::atomic::{AtomicI32, Ordering}};

/// For reading and for writing. No other program gets these.
fn pipe() -> (std::fs::File, std::fs::File) { let (from, to) = rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC).unwrap(); (from.into(), to.into()) }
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
    assert!(!file.read_exact(&mut some) && File::open(&path).unwrap().read_exact(&mut some));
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

#[test]
fn one_waits_for_many_files() {
    let (a, b) = (File::event().unwrap(), File::event().unwrap());
    let entry = |fd| Poll { fd, events: 1, revents: 0 };
    let mut entries = [entry(a.number()), entry(-1), entry(b.number())];
    assert_eq!((poll(&mut entries, 0), poll(&mut [], 1)), (Some(0), Some(0)));
    let add = |file: &File| assert!(file.write_all(&2u64.to_ne_bytes()));
    add(&b);
    add(&b);
    assert_eq!((poll(&mut entries, -1), entries.map(|entry| entry.revents)), (Some(1), [0, 0, 1]));
    let mut count = [0; 8];
    assert_eq!((b.read(&mut count), u64::from_ne_bytes(count), b.read(&mut count)), (Some(8), 4, None));
    // The system refuses this many.
    assert_eq!(poll(&mut vec![entry(-1); 2_000_000], 0), None);
}

#[test]
fn numbers_of_files_are_recognised() {
    use std::os::fd::{AsRawFd, IntoRawFd};
    let ((from, to), (other, _to)) = (pipe(), pipe());
    let [a, b, c] = [from.as_raw_fd(), to.as_raw_fd(), other.as_raw_fd()].map(pipe_number);
    assert!(a.is_some() && a == b && a != c);
    let file = std::fs::File::open("/dev/null").unwrap();
    assert!(is_open(file.as_raw_fd()) && pipe_number(file.as_raw_fd()).is_none());
    // No process has so many.
    assert!([-1, i32::MAX].iter().all(|&fd| !is_open(fd) && pipe_number(fd).is_none()));
    // SAFETY: Nothing else has it now.
    let own = unsafe { File::inherited(to.into_raw_fd()) };
    assert!(own.write_all(b"x"));
    drop(own);
    let mut all = String::new();
    std::io::Read::read_to_string(&mut &from, &mut all).unwrap();
    assert_eq!(all, "x", "it was closed");
}

#[test]
fn a_broken_pipe_is_an_error() {
    // Rust ignores these by itself, so the test needs one that does not.
    const NAME: &str = "a_broken_pipe_is_an_error";
    if let Ok(how) = std::env::var("DDB_SYSTEM_PIPE") {
        extern "C" { fn signal(number: i32, action: usize) -> usize; }
        // SAFETY: Zero is what a program starts with.
        unsafe { signal(13, 0); }
        if how == "ignore" { ignore_broken_pipes(); }
        let (from, to) = pipe();
        drop(from);
        // SAFETY: Nothing else has it now.
        let to = unsafe { File::inherited(std::os::fd::IntoRawFd::into_raw_fd(to)) };
        assert_eq!(to.write(b"x"), None);
        return;
    }
    let end = |how| std::os::unix::process::ExitStatusExt::signal(&Command::new(std::env::current_exe().unwrap()).args([NAME, "--exact"]).env("DDB_SYSTEM_PIPE", how).output().unwrap().status);
    assert_eq!((end("ignore"), end("")), (None, Some(13)));
}

#[test]
fn texts_have_a_limit() {
    let mut some = Text::<4>::default();
    assert!(some.push(b'a') && write!(some, "{}", 12).is_ok() && write!(some, "34").is_err() && !some.push(b'b'));
    assert_eq!(some.bytes(), b"a123");
    // SAFETY: Each text here is null or ends with a zero.
    let text = |start, most| unsafe { text(start, most) };
    assert_eq!((text(std::ptr::null(), 5), text(c"".as_ptr(), 0)), (None, Some((&b""[..], true))));
    assert_eq!([0, 2, 3, 9].map(|most| text(c"abc".as_ptr(), most)), [Some((&b""[..], false)), Some((b"ab", false)), Some((b"abc", true)), Some((b"abc", true))]);
}

#[test]
fn each_thread_has_its_own_number() {
    static ENDED: Mutex<Vec<usize>> = Mutex::new(Vec::new());
    extern "C" fn end(value: *mut std::ffi::c_void) { ENDED.lock().push(value.addr()); }
    static OWN: Local = Local::new(end);
    assert_eq!(OWN.get(), 0);
    let own = |value: usize| std::thread::spawn(move || { assert!(OWN.get() == 0 && OWN.set(value)); OWN.get() });
    assert_eq!([7, 0, 8].map(|value| own(value).join().unwrap()), [7, 0, 8]);
    assert_eq!((OWN.get(), &**ENDED.lock()), (0, &[7, 8][..]));
}
