//! `ANativeWindow`: the app's only window. The runtime lends it to the app during a
//! call, and the app keeps it for later calls as long as it holds a reference.
//!
//! What an app draws with OpenGL ES reaches the screen another way. It can also draw
//! into memory itself, but such pictures are not shown.
use crate::{put, table::Table, Handle};
use core::{ffi::c_char, mem::transmute, ptr, sync::atomic::{AtomicBool, Ordering}};
use ddb_system::{thread, Block, Mutex};

const INVALID: i32 = -22; // EINVAL
const BUSY: i32 = -16; // EBUSY
const RGBA_8888: i32 = 1;

#[repr(C)]
#[derive(Debug, PartialEq)]
pub struct Buffer { pub width: i32, pub height: i32, pub stride: i32, pub format: i32, pub bits: *mut u8, pub reserved: [u32; 6] }
#[repr(C)]
#[derive(Debug, PartialEq)]
pub struct Rect { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }

struct Window {
    /// Which of Java's surfaces this is, and its size at the start.
    generation: u32,
    first: (i32, i32),
    /// The size that the user gave the window, and the one that the app asked for.
    base: (i32, i32),
    size: (i32, i32),
    /// Java's references, valid during a call.
    call: Option<(Handle, Handle)>,
    /// Any thread may use it at any time.
    open: bool,
    /// The only thread that may do more than read the size.
    thread: i32,
    /// How often the app holds it.
    held: u32,
    /// What the app draws into at the moment.
    pixels: Option<Block<u8>>,
}
impl Window {
    fn is_usable(&self) -> bool { self.open || self.call.is_some() && self.thread == thread() }
}
// SAFETY: Java's references are only compared, never used as addresses.
unsafe impl Send for Window {}
static WINDOW: Mutex<Table<Window, 1>> = Mutex::new(Table::new(2));

fn with<T>(window: Handle, otherwise: T, work: impl FnOnce(&mut Window) -> T) -> T {
    match WINDOW.lock().get(window) { Some(window) if window.is_usable() => work(window), _ => otherwise }
}
fn size(width: i32, height: i32, most: i32) -> Option<(i32, i32)> {
    ((1..=most).contains(&width) && (1..=most).contains(&height)).then_some((width, height))
}

/// Called before the app gets a Surface: a new one, or the one that it still has.
/// The references are only valid during the call; the generation and size say which it is.
#[no_mangle]
pub extern "C" fn ddb_surface_persistent_begin(env: Handle, surface: Handle, generation: u32, width: i32, height: i32) -> i32 {
    let Some(first) = size(width, height, 2048).filter(|_| !env.is_null() && !surface.is_null() && generation != 0) else { return -1; };
    let mut table = WINDOW.lock();
    let call = Some((env, surface));
    if let Some((_, window)) = table.iter_mut().next() {
        if window.call.is_some() || window.thread != thread() || (window.generation, window.first) != (generation, first) { return -1; }
        window.call = call;
        return 0;
    }
    let window = Window { generation, first, base: first, size: first, call, open: false, thread: thread(), held: 0, pixels: None };
    if table.insert(window).is_some() { 0 } else { -1 }
}
/// Called after that. 0: the app still holds the window, 1: it let go of it, -1: an error.
#[no_mangle]
pub extern "C" fn ddb_surface_persistent_end(env: Handle, surface: Handle) -> i32 {
    let mut table = WINDOW.lock();
    let Some((handle, window)) = table.iter_mut().next() else { return -1; };
    if window.call != Some((env, surface)) || !window.is_usable() || window.pixels.is_some() { return -1; }
    window.call = None;
    if window.held != 0 { return 0; }
    table.remove(handle);
    1
}
/// Whether the app let go of its window: 0 if so.
#[no_mangle]
pub extern "C" fn ddb_surface_persistent_finish() -> i32 { if WINDOW.lock().is_full() { -1 } else { 0 } }
/// The user gave the window another size, at any time.
#[no_mangle]
pub extern "C" fn ddb_window_resize(width: i32, height: i32) -> i32 {
    let Some(size) = size(width, height, 4096) else { return INVALID; };
    match WINDOW.lock().iter_mut().next() {
        None => INVALID,
        Some((_, window)) if window.pixels.is_some() => BUSY,
        Some((_, window)) => { (window.base, window.size) = (size, size); 0 }
    }
}

/// In a runtime where any thread may use the window at any time, nothing lends it. Then Java is
/// asked what a Surface is.
static ANYONE: AtomicBool = AtomicBool::new(false);
#[no_mangle]
pub extern "C" fn ddb_window_open_to_all() -> i32 { ANYONE.store(true, Ordering::Relaxed); 0 }
fn open(env: Handle, surface: Handle) -> Handle {
    // SAFETY: The app gives its environment, and a Surface of Java.
    let Some(geometry) = (unsafe { geometry(env, surface) }) else { return ptr::null_mut(); };
    let (generation, width, height) = ((geometry >> 32) as u32, (geometry >> 16 & 0xffff) as i32, (geometry & 0xffff) as i32);
    let Some(first) = size(width, height, 4096).filter(|_| generation != 0) else { return ptr::null_mut(); };
    let mut table = WINDOW.lock();
    if let Some((handle, window)) = table.iter_mut().next() {
        if window.generation != generation || window.first != first {
            (window.generation, window.first, window.base, window.size) = (generation, first, first, first);
            window.pixels = None;
        }
        window.held += 1;
        return handle;
    }
    let window = Window { generation, first, base: first, size: first, call: None, open: true, thread: thread(), held: 1, pixels: None };
    table.insert(window).unwrap_or(ptr::null_mut())
}
/// The generation, width and height of a Surface, or `None` if it is something else.
///
/// # Safety
/// These are an environment of JNI for this thread, and a reference of Java or null.
unsafe fn geometry(env: Handle, surface: Handle) -> Option<i64> {
    type One = extern "C" fn(Handle);
    type Two = extern "C" fn(Handle, Handle) -> Handle;
    type Method = extern "C" fn(Handle, Handle, *const c_char, *const c_char) -> Handle;
    type Call = extern "C" fn(Handle, Handle, Handle, *const u64) -> i64;
    if env.is_null() || surface.is_null() { return None; }
    // SAFETY: An environment starts with the address of its functions.
    let functions = unsafe { env.cast::<*const usize>().read() };
    let function = |number| {
        // SAFETY: There are 233 of them.
        let place = unsafe { functions.add(number) };
        // SAFETY: As above.
        unsafe { place.read() }
    };
    // SAFETY: JNI says which function has which number: this is ExceptionClear.
    let clear = unsafe { transmute::<usize, One>(function(17)) };
    // SAFETY: DeleteLocalRef, whose result is not used.
    let delete = unsafe { transmute::<usize, Two>(function(23)) };
    // SAFETY: GetObjectClass.
    let class = unsafe { transmute::<usize, Two>(function(31)) };
    // SAFETY: GetMethodID.
    let method = unsafe { transmute::<usize, Method>(function(33)) };
    // SAFETY: CallLongMethodA.
    let call = unsafe { transmute::<usize, Call>(function(54)) };
    let class = class(env, surface);
    let method = method(env, class, c"ddbGeometrySnapshot".as_ptr(), c"()J".as_ptr());
    delete(env, class);
    if method.is_null() { clear(env); return None; }
    Some(call(env, surface, method, ptr::null()))
}

#[no_mangle]
pub extern "C" fn ANativeWindow_fromSurface(env: Handle, surface: Handle) -> Handle {
    if ANYONE.load(Ordering::Relaxed) { return open(env, surface); }
    let mut table = WINDOW.lock();
    let Some((handle, window)) = table.iter_mut().next() else { return ptr::null_mut(); };
    if window.call != Some((env, surface)) || !window.is_usable() { return ptr::null_mut(); }
    window.held += 1;
    handle
}
#[no_mangle]
pub extern "C" fn ANativeWindow_acquire(window: Handle) { with(window, (), |window| window.held += 1); }
#[no_mangle]
pub extern "C" fn ANativeWindow_release(window: Handle) { with(window, (), |window| window.held = window.held.saturating_sub(1)); }
// The size can be read at any time and in any thread, as on Android. Engines do so to
// know where the user touched.
#[no_mangle]
pub extern "C" fn ANativeWindow_getWidth(window: Handle) -> i32 { WINDOW.lock().get(window).map_or(INVALID, |window| window.size.0) }
#[no_mangle]
pub extern "C" fn ANativeWindow_getHeight(window: Handle) -> i32 { WINDOW.lock().get(window).map_or(INVALID, |window| window.size.1) }
#[no_mangle]
pub extern "C" fn ANativeWindow_getFormat(window: Handle) -> i32 { with(window, INVALID, |_| RGBA_8888) }
#[no_mangle]
pub extern "C" fn ANativeWindow_setBuffersGeometry(window: Handle, width: i32, height: i32, format: i32) -> i32 {
    if !matches!(format, 0 | RGBA_8888) { return INVALID; }
    with(window, INVALID, |window| {
        if window.pixels.is_some() { return BUSY; }
        let asked = if (width, height) == (0, 0) { Some(window.base) } else { size(width, height, 4096) };
        let Some(size) = asked else { return INVALID; };
        window.size = size;
        0
    })
}

/// # Safety
/// `out` is null or a place for the buffer, `dirty` is null or a place for a rectangle.
#[no_mangle]
pub unsafe extern "C" fn ANativeWindow_lock(window: Handle, out: *mut Buffer, dirty: *mut Rect) -> i32 {
    if out.is_null() { return INVALID; }
    with(window, INVALID, |window| {
        if window.pixels.is_some() { return BUSY; }
        let (width, height) = window.size;
        let stride = (width + 3) & !3;
        let Some(pixels) = Block::new(stride as usize * height as usize * 4) else { return -12; }; // ENOMEM
        let bits = window.pixels.insert(pixels).as_mut_ptr();
        // SAFETY: The caller promises this.
        unsafe { put(out, Buffer { width, height, stride, format: RGBA_8888, bits, reserved: [0; 6] }); }
        // The app has to draw all of it each time.
        // SAFETY: As above.
        unsafe { put(dirty, Rect { left: 0, top: 0, right: width, bottom: height }); }
        0
    })
}
/// The app may not use the memory from `ANativeWindow_lock` after this.
#[no_mangle]
pub extern "C" fn ANativeWindow_unlockAndPost(window: Handle) -> i32 {
    with(window, INVALID, |window| if window.pixels.take().is_some() { 0 } else { INVALID })
}
