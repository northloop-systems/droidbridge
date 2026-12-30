//! What the game's side needs from the system, as safe functions. This is the
//! only place that declares functions of the C library, which is Android's.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{ffi::{c_char, c_int, c_void, CStr}, fmt, ptr::{self, NonNull}, slice, sync::atomic::{AtomicBool, AtomicU8, Ordering}};

mod c {
    use super::{c_char, c_int, c_void, Poll};
    extern "C" {
        pub fn open(path: *const c_char, flags: c_int, ...) -> c_int;
        pub fn close(fd: c_int) -> c_int;
        pub fn read(fd: c_int, to: *mut c_void, size: usize) -> isize;
        pub fn write(fd: c_int, from: *const c_void, size: usize) -> isize;
        pub fn ioctl(fd: c_int, request: c_int, ...) -> c_int;
        pub fn poll(entries: *mut Poll, count: usize, milliseconds: c_int) -> c_int;
        pub fn eventfd(start: u32, flags: c_int) -> c_int;
        pub fn fcntl(fd: c_int, command: c_int, ...) -> c_int;
        pub fn readlink(path: *const c_char, to: *mut u8, size: usize) -> isize;
        pub fn signal(number: c_int, action: usize) -> usize;
        pub fn access(path: *const c_char, mode: c_int) -> c_int;
        pub fn clock_gettime(clock: c_int, out: *mut [i64; 2]) -> c_int;
        pub fn nanosleep(time: *const [i64; 2], left: *mut [i64; 2]) -> c_int;
        pub fn sched_yield() -> c_int;
        pub fn gettid() -> c_int;
        pub fn setenv(name: *const c_char, value: *const c_char, overwrite: c_int) -> c_int;
        pub fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
        pub fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
        pub fn malloc(size: usize) -> *mut c_void;
        pub fn free(block: *mut c_void);
        pub fn pthread_create(id: *mut usize, attributes: *const c_void, run: extern "C" fn(*mut c_void) -> *mut c_void, data: *mut c_void) -> c_int;
        pub fn pthread_join(id: usize, result: *mut *mut c_void) -> c_int;
        pub fn pthread_key_create(key: *mut u32, end: extern "C" fn(*mut c_void)) -> c_int;
        pub fn pthread_getspecific(key: u32) -> *mut c_void;
        pub fn pthread_setspecific(key: u32, value: *const c_void) -> c_int;
        pub fn _exit(status: c_int) -> !;
        pub fn abort() -> !;
    }
}

// Each library for Android has these, and ends the app if something is wrong in it.
#[cfg(target_os = "android")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! { abort() }
#[cfg(target_os = "android")]
#[no_mangle]
extern "C" fn rust_eh_personality() -> ! { abort() }

/// A file to wait for: for what, and what is the case. A negative number is no file.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Poll { pub fd: c_int, pub events: i16, pub revents: i16 }
/// Wait for one of them, forever if the time is negative. Returns how many are ready,
/// and `None` if a signal came.
pub fn poll(entries: &mut [Poll], milliseconds: i32) -> Option<usize> {
    // SAFETY: There are that many entries.
    usize::try_from(unsafe { c::poll(entries.as_mut_ptr(), entries.len(), milliseconds) }).ok()
}
/// Whether there is an open file with this number.
pub fn is_open(fd: c_int) -> bool {
    // SAFETY: This only asks for its flags.
    unsafe { c::fcntl(fd, 1) >= 0 }
}
/// Which pipe the open file with this number is, if it is one without a name.
pub fn pipe_number(fd: c_int) -> Option<u64> {
    let (mut path, mut link) = (Text::<32>::new(), [0; 64]);
    fmt::Write::write_fmt(&mut path, format_args!("/proc/self/fd/{fd}\0")).ok()?;
    let path = CStr::from_bytes_with_nul(path.bytes()).ok()?;
    // SAFETY: The path ends with a zero, and there is that much room.
    let size = usize::try_from(unsafe { c::readlink(path.as_ptr(), link.as_mut_ptr(), link.len()) }).ok()?;
    core::str::from_utf8(&link[..size]).ok()?.strip_prefix("pipe:[")?.strip_suffix(']')?.parse().ok()
}

/// An open file, closed when it is dropped.
#[derive(Debug)]
pub struct File(c_int);
/// The channel to the Java side, and the log.
pub static INPUT: File = File(0);
pub static OUTPUT: File = File(1);
pub static ERRORS: File = File(2);

const CLOSE_ON_EXEC: c_int = 0o2000000;
impl File {
    fn with(path: &CStr, flags: c_int) -> Option<Self> {
        // SAFETY: The path ends with a zero, and there is a mode in case the file is new.
        let fd = unsafe { c::open(path.as_ptr(), flags | CLOSE_ON_EXEC, 0o600) };
        (fd >= 0).then_some(Self(fd))
    }
    /// For reading.
    pub fn open(path: &CStr) -> Option<Self> { Self::with(path, 0) }
    /// An empty file, which only this user can read.
    pub fn create(path: &CStr) -> Option<Self> { Self::with(path, 0o1101) }
    /// A named pipe that never makes the caller wait. It is open for both
    /// directions, so it stays usable when the other side ends.
    pub fn pipe(path: &CStr) -> Option<Self> { Self::with(path, 0o4002) }
    /// A counter that is ready to be read when something was written to it. It never
    /// makes the caller wait.
    pub fn event() -> Option<Self> {
        // SAFETY: This only makes a new file.
        let fd = unsafe { c::eventfd(0, 0o4000 | CLOSE_ON_EXEC) };
        (fd >= 0).then_some(Self(fd))
    }
    /// One that this program was started with.
    ///
    /// # Safety
    /// Nothing else may use or close this number.
    pub const unsafe fn inherited(fd: c_int) -> Self { Self(fd) }
    pub fn number(&self) -> c_int { self.0 }

    /// Some of what is there: zero bytes at the end, `None` if nothing can be read now.
    pub fn read(&self, to: &mut [u8]) -> Option<usize> {
        // SAFETY: There is room for that many bytes.
        usize::try_from(unsafe { c::read(self.0, to.as_mut_ptr().cast(), to.len()) }).ok()
    }
    /// All of a file, as far as there is room.
    pub fn read_all(&self, to: &mut [u8]) -> usize {
        let mut size = 0;
        while size < to.len() {
            match self.read(&mut to[size..]) { Some(n @ 1..) => size += n, _ => break }
        }
        size
    }
    /// Fill this, or say that it did not work.
    #[must_use]
    pub fn read_exact(&self, to: &mut [u8]) -> bool { self.read_all(to) == to.len() }
    /// Returns how much was written, `None` if nothing can be written now.
    pub fn write(&self, data: &[u8]) -> Option<usize> {
        // SAFETY: There are that many bytes.
        usize::try_from(unsafe { c::write(self.0, data.as_ptr().cast(), data.len()) }).ok()
    }
    #[must_use]
    pub fn write_all(&self, mut data: &[u8]) -> bool {
        while !data.is_empty() {
            match self.write(data) { Some(n @ 1..) => data = &data[n..], _ => return false }
        }
        true
    }
    /// How many bytes wait in a pipe.
    pub fn waiting(&self) -> Option<usize> {
        let mut count: c_int = 0;
        // SAFETY: This request, FIONREAD, writes one integer.
        if unsafe { c::ioctl(self.0, 0x541b, ptr::from_mut(&mut count)) } != 0 { return None; }
        usize::try_from(count).ok()
    }
    /// Wait until there is something to read, but no longer than this.
    pub fn wait(&self, milliseconds: i32) {
        let mut entry = Poll { fd: self.0, events: 1, revents: 0 };
        // SAFETY: There is one entry.
        unsafe { c::poll(&mut entry, 1, milliseconds.max(0)); }
    }
}
impl Drop for File {
    fn drop(&mut self) {
        // SAFETY: Only this object has the file, and it is gone after this.
        unsafe { c::close(self.0); }
    }
}

/// Text of a limited size.
pub struct Text<const N: usize> { bytes: [u8; N], length: usize }
impl<const N: usize> Default for Text<N> { fn default() -> Self { Self::new() } }
impl<const N: usize> Text<N> {
    pub const fn new() -> Self { Self { bytes: [0; N], length: 0 } }
    pub fn bytes(&self) -> &[u8] { &self.bytes[..self.length] }
    /// Returns whether there was room.
    pub fn push(&mut self, byte: u8) -> bool {
        let Some(place) = self.bytes.get_mut(self.length) else { return false; };
        *place = byte;
        self.length += 1;
        true
    }
}
impl<const N: usize> fmt::Write for Text<N> {
    fn write_str(&mut self, text: &str) -> fmt::Result { if text.bytes().all(|b| self.push(b)) { Ok(()) } else { Err(fmt::Error) } }
}
/// A text from C, up to this size, and whether that is all of it.
///
/// # Safety
/// It ends with a zero, and stays the same while it is used.
pub unsafe fn text<'a>(start: *const c_char, most: usize) -> Option<(&'a [u8], bool)> {
    if start.is_null() { return None; }
    let start = start.cast::<u8>();
    let (mut length, mut end) = (0, start);
    let complete = loop {
        // SAFETY: Everything before this is there and not the zero, so this is there too.
        if unsafe { end.read() } == 0 { break true; }
        if length == most { break false; }
        length += 1;
        // SAFETY: As above.
        end = unsafe { end.add(1) };
    };
    // SAFETY: That many bytes were just read.
    Some((unsafe { slice::from_raw_parts(start, length) }, complete))
}

/// Formatted text for a file, written in large pieces.
pub struct Writer<'a> { file: &'a File, buffer: [u8; 1024], length: usize }
impl<'a> Writer<'a> {
    pub fn new(file: &'a File) -> Self { Self { file, buffer: [0; 1024], length: 0 } }
    pub fn flush(&mut self) -> bool {
        let length = core::mem::take(&mut self.length);
        self.file.write_all(&self.buffer[..length])
    }
}
impl fmt::Write for Writer<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for part in text.as_bytes().chunks(self.buffer.len()) {
            if self.length + part.len() > self.buffer.len() && !self.flush() { return Err(fmt::Error); }
            self.buffer[self.length..][..part.len()].copy_from_slice(part);
            self.length += part.len();
        }
        Ok(())
    }
}
impl Drop for Writer<'_> { fn drop(&mut self) { self.flush(); } }

pub fn exists(path: &CStr) -> bool {
    // SAFETY: The path ends with a zero.
    unsafe { c::access(path.as_ptr(), 4) == 0 }
}
/// Time since the computer started, without the time it slept, in nanoseconds.
pub fn uptime() -> i64 {
    let mut now = [0i64; 2];
    // SAFETY: There is room for the seconds and the nanoseconds.
    if unsafe { c::clock_gettime(1, &mut now) } != 0 { return 0; }
    now[0] * 1_000_000_000 + now[1]
}
/// Sleep for so many nanoseconds, or less if a signal comes.
pub fn sleep(nanoseconds: i64) {
    let time = [nanoseconds.max(0) / 1_000_000_000, nanoseconds.max(0) % 1_000_000_000];
    // SAFETY: The time is valid, and nobody asks for what is left of it.
    unsafe { c::nanosleep(&time, ptr::null_mut()); }
}
/// From now on, writing to a pipe that nobody reads is an error and does not end the app.
pub fn ignore_broken_pipes() {
    // SAFETY: 1 stands for ignoring the signal, which is SIGPIPE.
    unsafe { c::signal(13, 1); }
}
/// The number of this thread.
pub fn thread() -> i32 {
    // SAFETY: This always works.
    unsafe { c::gettid() }
}
pub fn exit(status: i32) -> ! {
    // SAFETY: Nothing here needs to be cleaned up.
    unsafe { c::_exit(status) }
}
pub fn abort() -> ! {
    // SAFETY: This always works.
    unsafe { c::abort() }
}
/// Set a variable of the environment, unless it is set already.
///
/// # Safety
/// No other thread may use the environment at the same time.
pub unsafe fn default_variable(name: &CStr, value: &CStr) -> bool {
    // SAFETY: Both end with a zero, and the caller promises the rest.
    unsafe { c::setenv(name.as_ptr(), value.as_ptr(), 0) == 0 }
}

/// A library that stays loaded.
#[derive(Clone, Copy)]
pub struct Library(NonNull<c_void>);
// SAFETY: The system's loader can be used in any thread.
unsafe impl Send for Library {}
impl Library {
    /// # Safety
    /// This runs the library's own start code.
    pub unsafe fn open(path: &CStr) -> Option<Self> {
        // SAFETY: The path ends with a zero; the caller trusts the library.
        NonNull::new(unsafe { c::dlopen(path.as_ptr(), 2) }).map(Self)
    }
    pub fn symbol(self, name: &CStr) -> Option<NonNull<c_void>> {
        // SAFETY: The library is loaded, and the name ends with a zero.
        NonNull::new(unsafe { c::dlsym(self.0.as_ptr(), name.as_ptr()) })
    }
}

/// Memory from the C library, all zero at first. The size is known only to its owner.
pub struct Block<T: Copy> { start: NonNull<T>, length: usize }
/// # Safety
/// Any bytes must be a valid value of the type.
pub unsafe trait Plain: Copy {}
// SAFETY: These are only numbers.
unsafe impl Plain for u8 {}
// SAFETY: As above.
unsafe impl Plain for u16 {}
// SAFETY: As above.
unsafe impl Plain for f32 {}
impl<T: Plain> Block<T> {
    pub fn new(length: usize) -> Option<Self> {
        let size = length.max(1).checked_mul(size_of::<T>())?;
        // SAFETY: The size is not zero.
        let start = NonNull::new(unsafe { c::malloc(size) })?.cast::<T>();
        // SAFETY: The block is that large, and aligned for everything.
        unsafe { start.as_ptr().cast::<u8>().write_bytes(0, size); }
        Some(Self { start, length })
    }
    /// Let go of it, for `free` to end it later.
    pub fn leak(self) -> *mut T {
        let start = self.start.as_ptr();
        core::mem::forget(self);
        start
    }
}
impl<T: Copy> core::ops::Deref for Block<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        // SAFETY: The block has that many values, set since it was made.
        unsafe { slice::from_raw_parts(self.start.as_ptr(), self.length) }
    }
}
impl<T: Copy> core::ops::DerefMut for Block<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        // SAFETY: As above, and nobody else has it.
        unsafe { slice::from_raw_parts_mut(self.start.as_ptr(), self.length) }
    }
}
impl<T: Copy> Drop for Block<T> {
    fn drop(&mut self) {
        // SAFETY: It came from there, and is not used after this.
        unsafe { free(self.start.as_ptr()) }
    }
}
// SAFETY: A block is the only owner of its memory.
unsafe impl<T: Copy + Send> Send for Block<T> {}
// SAFETY: Without `&mut`, it can only be read.
unsafe impl<T: Copy + Sync> Sync for Block<T> {}
/// # Safety
/// `start` is null or comes from `Block::leak`, and is not used after this.
pub unsafe fn free<T>(start: *mut T) {
    // SAFETY: The caller promises this.
    unsafe { c::free(start.cast()) }
}

/// A thread that `join` waits for. Dropping this lets it run on.
pub struct Thread(usize);
extern "C" fn run(work: *mut c_void) -> *mut c_void {
    // SAFETY: `spawn` passes this function as the data.
    let work = unsafe { core::mem::transmute::<*mut c_void, fn()>(work) };
    work();
    ptr::null_mut()
}
pub fn spawn(work: fn()) -> Option<Thread> {
    let mut id = 0;
    // SAFETY: `run` takes the function that is passed here.
    (unsafe { c::pthread_create(&mut id, ptr::null(), run, work as *mut c_void) } == 0).then_some(Thread(id))
}
impl Thread {
    pub fn join(self) {
        // SAFETY: The thread exists, since nothing else can have joined it.
        unsafe { c::pthread_join(self.0, ptr::null_mut()); }
    }
}

/// A number that each thread has for itself, zero at first.
pub struct Local { key: Once<u32>, end: extern "C" fn(*mut c_void) }
impl Local {
    /// When a thread ends, `end` gets its number, unless that is zero.
    pub const fn new(end: extern "C" fn(*mut c_void)) -> Self { Self { key: Once::new(), end } }
    pub fn get(&self) -> usize {
        let Some(&key) = self.key.get() else { return 0; };
        // SAFETY: The key exists.
        unsafe { c::pthread_getspecific(key) }.addr()
    }
    #[must_use]
    pub fn set(&self, value: usize) -> bool {
        let make = || {
            let mut key = 0;
            // SAFETY: There is room for the key.
            (unsafe { c::pthread_key_create(&mut key, self.end) } == 0).then_some(key)
        };
        // SAFETY: The key exists, and the value is only a number.
        self.key.get_or(make).is_some_and(|&key| unsafe { c::pthread_setspecific(key, ptr::without_provenance(value)) } == 0)
    }
}

/// A value that one thread uses at a time.
pub struct Mutex<T> { taken: AtomicBool, value: core::cell::UnsafeCell<T> }
// SAFETY: The value is only reached through a guard, and there is one at most.
unsafe impl<T: Send> Sync for Mutex<T> {}
/// It stays in its thread.
pub struct Guard<'a, T>(&'a Mutex<T>, core::marker::PhantomData<*const ()>);
impl<T> Mutex<T> {
    pub const fn new(value: T) -> Self { Self { taken: AtomicBool::new(false), value: core::cell::UnsafeCell::new(value) } }
    /// Waits for whoever has it. Taking it twice in one thread waits forever.
    pub fn lock(&self) -> Guard<'_, T> {
        while self.taken.swap(true, Ordering::Acquire) {
            // SAFETY: This always works.
            unsafe { c::sched_yield(); }
        }
        Guard(self, core::marker::PhantomData)
    }
}
impl<T> core::ops::Deref for Guard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SAFETY: This is the only guard.
        unsafe { &*self.0.value.get() }
    }
}
impl<T> core::ops::DerefMut for Guard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: This is the only guard.
        unsafe { &mut *self.0.value.get() }
    }
}
impl<T> Drop for Guard<'_, T> { fn drop(&mut self) { self.0.taken.store(false, Ordering::Release); } }

/// A value that is set once and then only read.
pub struct Once<T> { state: AtomicU8, value: core::cell::UnsafeCell<Option<T>> }
const EMPTY: u8 = 0;
const BUSY: u8 = 1;
const SET: u8 = 2;
// SAFETY: One thread at most sets the value, and nothing reads it before.
unsafe impl<T: Send + Sync> Sync for Once<T> {}
impl<T> Default for Once<T> { fn default() -> Self { Self::new() } }
impl<T> Once<T> {
    pub const fn new() -> Self { Self { state: AtomicU8::new(EMPTY), value: core::cell::UnsafeCell::new(None) } }
    pub fn get(&self) -> Option<&T> {
        if self.state.load(Ordering::Acquire) != SET { return None; }
        // SAFETY: It is set, so it never changes again.
        unsafe { (*self.value.get()).as_ref() }
    }
    /// The value, made now if there is none. Without one, the next call tries again.
    pub fn get_or(&self, make: impl FnOnce() -> Option<T>) -> Option<&T> {
        loop {
            match self.state.compare_exchange(EMPTY, BUSY, Ordering::Acquire, Ordering::Acquire) {
                Ok(_) => break,
                Err(SET) => return self.get(),
                // SAFETY: This always works.
                Err(_) => unsafe { c::sched_yield(); },
            }
        }
        let made = make();
        let state = if made.is_some() { SET } else { EMPTY };
        // SAFETY: Only one thread gets from empty to here, and nobody reads the value yet.
        unsafe { *self.value.get() = made; }
        self.state.store(state, Ordering::Release);
        self.get()
    }
}
