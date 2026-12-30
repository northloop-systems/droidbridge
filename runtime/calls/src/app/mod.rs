//! The app's side. `env.rs` has the functions of JNI, which the app calls.
use crate::link::{ask, Channel, Message, Side, CHANNELS, CHANNELS_AT, FILE, GUEST_ASKS, HOST_ASKS, MAIN};
use core::{ffi::{c_char, c_int, c_void}, fmt::Write, ptr, slice, sync::atomic::{AtomicPtr, Ordering}};
use ddb_system::{Mutex, Writer, ERRORS};

mod env;
mod libraries;
mod patch;
mod registers;
mod shapes;
mod shared;
mod threads;

extern "C" {
    fn mmap(address: *mut c_void, size: usize, access: c_int, kind: c_int, file: c_int, at: i64) -> *mut c_void;
    fn pread(file: c_int, to: *mut c_void, size: usize, at: i64) -> isize;
    fn pwrite(file: c_int, from: *const c_void, size: usize, at: i64) -> isize;
    fn pthread_create(id: *mut usize, attributes: *const c_void, run: extern "C" fn(*mut c_void) -> *mut c_void, data: *mut c_void) -> c_int;
    fn pthread_detach(id: usize) -> c_int;
    fn malloc(size: usize) -> *mut c_void;
    fn free(block: *mut c_void);
    fn strlen(text: *const c_char) -> usize;
}
const READ_WRITE: c_int = 3;
const SHARED: c_int = 1;

/// A line for the log.
fn complain(line: core::fmt::Arguments) {
    let mut to = Writer::new(&ERRORS);
    let _ = to.write_fmt(line);
    let _ = to.write_str("\n");
    to.flush();
}
/// Nothing sensible can follow.
fn give_up(line: core::fmt::Arguments) -> ! {
    complain(line);
    ddb_system::exit(1)
}

/// Text of the app without its zero. Null counts as empty.
///
/// # Safety
/// The text is null or ends with a zero, and stays as it is meanwhile.
unsafe fn bytes<'a>(text: *const c_char) -> &'a [u8] {
    if text.is_null() { return &[]; }
    // SAFETY: The caller promises this.
    unsafe { slice::from_raw_parts(text.cast(), strlen(text)) }
}

static ALL: AtomicPtr<Channel> = AtomicPtr::new(ptr::null_mut());
fn channels() -> &'static [Channel] {
    // SAFETY: `run` put them there before any other thread started, and they stay.
    unsafe { slice::from_raw_parts(ALL.load(Ordering::Relaxed), CHANNELS) }
}

/// Do what Java's side asks.
fn serve(channel: &Channel, message: Message) {
    let [first, second, third, ..] = message.numbers;
    match message.what {
        ask::LOAD => libraries::load(channel),
        ask::FIND => libraries::find(channel),
        // SAFETY: Java's side has the address from `find` or from the app, with the shape that Java knows.
        ask::CALL | ask::CALL_C => unsafe { registers::call(channel, first as usize, second as u8, third as usize, message.what == ask::CALL_C) },
        other => give_up(format_args!("DDB Java's side asks for {other}")),
    }
}

extern "C" fn for_java(channel: *mut c_void) -> *mut c_void {
    let index = channel.addr();
    threads::enter(index);
    channels()[index].serve(Side::Guest, &mut serve);
    threads::forget();
    channels()[index].give_back();
    ptr::null_mut()
}
/// Starts a thread for each of Java's threads that calls the app.
extern "C" fn starter(_: *mut c_void) -> *mut c_void {
    channels()[HOST_ASKS].serve(Side::Guest, &mut |channel, message| {
        let started = start(for_java, message.numbers[0] as usize);
        channel.answer(Side::Guest, [started.into(), 0], &[]);
    });
    ptr::null_mut()
}
fn start(run: extern "C" fn(*mut c_void) -> *mut c_void, data: usize) -> bool {
    let mut id = 0;
    // SAFETY: The data is only a number.
    let made = unsafe { pthread_create(&mut id, ptr::null(), run, ptr::without_provenance_mut(data)) } == 0;
    // SAFETY: The thread exists, and nothing else has its number.
    made && unsafe { pthread_detach(id) } == 0
}

/// Ask Java's side for something that is not for one thread.
fn ask_starter(what: u32, numbers: &[u64], parts: &[&[u8]]) -> [u64; 2] {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock();
    channels()[GUEST_ASKS].ask(Side::Guest, what, numbers, parts, &mut |_, _| give_up(format_args!("DDB Java's side does not start a thread")))
}

/// # Safety
/// File 5 is the one that both sides share, and nothing here has started yet.
pub unsafe fn run() -> i32 {
    // SAFETY: Nothing else is there, as the system picks the place.
    let all = unsafe { mmap(ptr::null_mut(), CHANNELS * size_of::<Channel>(), READ_WRITE, SHARED, FILE, CHANNELS_AT as i64) };
    if all.addr() == usize::MAX { give_up(format_args!("DDB the shared memory is missing")); }
    ALL.store(all.cast(), Ordering::Relaxed);
    if !libraries::prepare() || !start(starter, 0) { give_up(format_args!("DDB the app's side cannot start")); }
    threads::enter(MAIN);
    channels()[MAIN].serve(Side::Guest, &mut serve);
    // Threads of the app may still run.
    ddb_system::exit(0)
}
