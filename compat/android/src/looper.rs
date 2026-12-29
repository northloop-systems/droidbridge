//! `ALooper`: how a thread of an app waits for files and for other threads.
//!
//! A looper belongs to the thread that made it. It only waits for the app's files and
//! never opens or closes one, so the app has to remove a file before it closes it. It
//! does not connect to the loopers of Java.
use crate::{put, table::Table, Handle};
use core::{ffi::c_void, ptr};
use ddb_system::{is_open, poll, uptime, File, Local, Mutex, Poll};

pub const WAKE: i32 = -1;
pub const CALLBACK: i32 = -2;
pub const TIMEOUT: i32 = -3;
pub const ERROR: i32 = -4;
/// What to wait for, here and in the system.
const INPUT: i32 = 1;
const OUTPUT: i32 = 2;
const POLL_INPUT: i16 = 1;
const POLL_OUTPUT: i16 = 4;
const FILES: usize = 32;

/// Gets the file, what happened and its data. Zero means that it is not needed any more.
pub type Callback = unsafe extern "C" fn(i32, i32, Handle) -> i32;

/// A file that a looper waits for. The number tells it from a later one for the same file.
#[derive(Clone, Copy)]
struct Watch { number: u64, fd: i32, ident: i32, events: i32, callback: Option<Callback>, data: usize }
#[derive(Clone, Copy)]
struct Ready { watch: Watch, events: i32 }
struct Looper {
    /// Whether its thread still runs. After that, it only remains for who holds it.
    alive: bool,
    held: u32,
    /// Whether files without a callback are allowed.
    plain: bool,
    wake: File,
    files: [Option<Watch>; FILES],
    /// What was found, but not told to the app yet.
    ready: [Option<Ready>; FILES],
    polling: bool,
    waiting: bool,
}
impl Looper {
    fn wake(&self) { self.wake.write(&1u64.to_ne_bytes()); }
    /// It has to know if its files change while it waits.
    fn changed(&self) { if self.waiting { self.wake(); } }
    fn has(&self, watch: Watch) -> bool { self.files.iter().flatten().any(|file| file.number == watch.number) }
    fn next(&mut self) -> Option<Ready> {
        while let Some(ready) = self.ready.iter_mut().find_map(Option::take) {
            if self.has(ready.watch) { return Some(ready); }
        }
        None
    }
}

static ALL: Mutex<Table<Looper, 16>> = Mutex::new(Table::new(5));
static OWN: Local = Local::new(ended);
extern "C" fn ended(looper: *mut c_void) {
    let mut all = ALL.lock();
    let Some(own) = all.get(looper) else { return; };
    own.alive = false;
    if own.held == 0 { all.remove(looper); }
}
/// Use a looper whose thread still runs.
fn with<T>(looper: Handle, otherwise: T, work: impl FnOnce(&mut Looper) -> T) -> T {
    match ALL.lock().get(looper) { Some(looper) if looper.alive => work(looper), _ => otherwise }
}

#[no_mangle]
pub extern "C" fn ALooper_forThread() -> Handle {
    // Zero is no looper.
    ptr::without_provenance_mut(OWN.get())
}
#[no_mangle]
pub extern "C" fn ALooper_prepare(options: i32) -> Handle {
    if options & !1 != 0 { return ptr::null_mut(); }
    let own = ALooper_forThread();
    if !own.is_null() { return own; }
    let Some(wake) = File::event() else { return ptr::null_mut(); };
    let looper = Looper { alive: true, held: 0, plain: options == 1, wake, files: [None; FILES], ready: [None; FILES], polling: false, waiting: false };
    let mut all = ALL.lock();
    let Some(handle) = all.insert(looper) else { return ptr::null_mut(); };
    if !OWN.set(handle.addr()) { all.remove(handle); return ptr::null_mut(); }
    handle
}
#[no_mangle]
pub extern "C" fn ALooper_acquire(looper: Handle) {
    if let Some(looper) = ALL.lock().get(looper) { looper.held = looper.held.saturating_add(1); }
}
#[no_mangle]
pub extern "C" fn ALooper_release(looper: Handle) {
    let mut all = ALL.lock();
    let Some(own) = all.get(looper) else { return; };
    own.held = own.held.saturating_sub(1);
    if own.held == 0 && !own.alive { all.remove(looper); }
}
#[no_mangle]
pub extern "C" fn ALooper_wake(looper: Handle) { with(looper, (), |looper| looper.wake()); }

/// # Safety
/// The callback is one, and works until the file is removed.
#[no_mangle]
pub unsafe extern "C" fn ALooper_addFd(looper: Handle, fd: i32, ident: i32, events: i32, callback: Option<Callback>, data: Handle) -> i32 {
    static NUMBER: Mutex<u64> = Mutex::new(0);
    if events & !31 != 0 || events & (INPUT | OUTPUT) == 0 || !is_open(fd) { return -1; }
    with(looper, -1, |looper| {
        if fd == looper.wake.number() || (callback.is_none() && (!looper.plain || ident < 0)) { return -1; }
        let old = looper.files.iter().position(|file| file.is_some_and(|file| file.fd == fd));
        let Some(place) = old.or_else(|| looper.files.iter().position(Option::is_none)) else { return -1; };
        let number = { let mut last = NUMBER.lock(); *last += 1; *last };
        looper.files[place] = Some(Watch { number, fd, ident, events, callback, data: data.addr() });
        looper.changed();
        1
    })
}
#[no_mangle]
pub extern "C" fn ALooper_removeFd(looper: Handle, fd: i32) -> i32 {
    with(looper, -1, |looper| {
        if fd < 0 { return -1; }
        let Some(place) = looper.files.iter_mut().find(|file| file.is_some_and(|file| file.fd == fd)) else { return 0; };
        *place = None;
        looper.changed();
        1
    })
}

/// What the system said about a file, in Android's terms.
fn events(found: i16) -> i32 {
    // Each looks the same in the system, apart from the order. Urgent input is input too.
    [(1 | 2, INPUT), (4, OUTPUT), (8, 4), (16, 8), (32, 16)].into_iter().filter(|(system, _)| found & system != 0).map(|(_, event)| event).sum()
}
/// Where the app wants to know which file is ready, each of them null or a place for it.
#[derive(Clone, Copy)]
struct Out { fd: *mut i32, events: *mut i32, data: *mut Handle }
impl Out {
    /// # Safety
    /// Each is null or a place for its value.
    unsafe fn put(self, fd: i32, events: i32, data: usize) {
        // SAFETY: The caller promises this.
        unsafe { put(self.fd, fd); }
        // SAFETY: As above.
        unsafe { put(self.events, events); }
        // SAFETY: As above.
        unsafe { put(self.data, ptr::without_provenance_mut(data)); }
    }
}

/// Wait once. Returns the number of a file without a callback, or one of the results above.
///
/// # Safety
/// Each pointer is null or a place for its value.
#[no_mangle]
pub unsafe extern "C" fn ALooper_pollOnce(milliseconds: i32, fd: *mut i32, events: *mut i32, data: *mut Handle) -> i32 {
    let out = Out { fd, events, data };
    // SAFETY: The caller promises this.
    unsafe { out.put(0, 0, 0); }
    let own = ALooper_forThread();
    let (mut files, mut entries) = ([None; FILES], [Poll { fd: -1, events: 0, revents: 0 }; FILES + 1]);
    let (result, ready) = match with(own, Begun::Refused, |looper| looper.begin(&mut files, &mut entries)) {
        Begun::Refused => (ERROR, None),
        Begun::Found(ready) => (ERROR, Some(ready)),
        Begun::Waits => {
            let count = poll(&mut entries, milliseconds);
            let ready = with(own, [None; FILES], |looper| looper.sort(&files, &entries));
            let mut called = false;
            for Ready { watch, events } in ready.into_iter().flatten() {
                // An earlier callback may have removed it.
                let Some(callback) = watch.callback.filter(|_| with(own, false, |looper| looper.has(watch))) else { continue; };
                called = true;
                // SAFETY: The app promised this when it added the file.
                if unsafe { callback(watch.fd, events, ptr::without_provenance_mut(watch.data)) } != 0 { continue; }
                with(own, (), |looper| for file in &mut looper.files { if file.is_some_and(|file| file.number == watch.number) { *file = None; } });
            }
            let result = match count { _ if called => CALLBACK, None => ERROR, Some(0) => TIMEOUT, Some(_) => WAKE };
            (result, with(own, None, |looper| { looper.polling = false; looper.next() }))
        }
    };
    let Some(Ready { watch, events }) = ready else { return result; };
    // SAFETY: The caller promises this.
    unsafe { out.put(watch.fd, events, watch.data); }
    watch.ident
}
type Files = [Option<Watch>; FILES];
/// The system's list has the file for `ALooper_wake` first.
type Entries = [Poll; FILES + 1];
enum Begun { Refused, Found(Ready), Waits }
impl Looper {
    /// Before waiting: say what for, unless something is still there from last time.
    fn begin(&mut self, files: &mut Files, entries: &mut Entries) -> Begun {
        // It was called from a callback.
        if self.polling { return Begun::Refused; }
        if let Some(ready) = self.next() { return Begun::Found(ready); }
        (self.polling, self.waiting, *files) = (true, true, self.files);
        entries[0] = Poll { fd: self.wake.number(), events: POLL_INPUT, revents: 0 };
        for (entry, file) in entries[1..].iter_mut().zip(files) {
            let Some(file) = file else { continue; };
            let input = if file.events & INPUT != 0 { POLL_INPUT } else { 0 };
            let output = if file.events & OUTPUT != 0 { POLL_OUTPUT } else { 0 };
            *entry = Poll { fd: file.fd, events: input | output, revents: 0 };
        }
        Begun::Waits
    }
    /// After waiting: remember what is ready for the app, and return what has callbacks.
    fn sort(&mut self, files: &Files, entries: &Entries) -> [Option<Ready>; FILES] {
        self.waiting = false;
        // This makes it zero again. Nothing is there if nobody woke it.
        self.wake.read(&mut [0; 8]);
        let mut callbacks = [None; FILES];
        for (i, (file, entry)) in files.iter().zip(&entries[1..]).enumerate() {
            let (Some(watch), events) = (*file, events(entry.revents)) else { continue; };
            if events == 0 || !self.has(watch) { continue; }
            let list = if watch.callback.is_some() { &mut callbacks } else { &mut self.ready };
            list[i] = Some(Ready { watch, events });
        }
        callbacks
    }
}

/// Wait until something else than a callback happens.
///
/// # Safety
/// As for `ALooper_pollOnce`.
#[no_mangle]
pub unsafe extern "C" fn ALooper_pollAll(milliseconds: i32, fd: *mut i32, events: *mut i32, data: *mut Handle) -> i32 {
    let end = uptime() + i64::from(milliseconds) * 1_000_000;
    let mut left = milliseconds;
    loop {
        // SAFETY: The caller promises this.
        let result = unsafe { ALooper_pollOnce(left, fd, events, data) };
        if result != CALLBACK { return result; }
        if milliseconds >= 0 {
            // Rounded up, so that it never ends early.
            left = ((end - uptime()).max(0) as u64).div_ceil(1_000_000) as i32;
            if left == 0 { return TIMEOUT; }
        }
    }
}
