//! Explicit installed-Surface EGL adapter. A real managed receipt backs the
//! guest ANativeWindow; the host uses Mesa offscreen EGL to render it.
use super::{ddb_egl_wire, read, write, Token, DISPLAY, CONFIG, CURRENT, OUT_FD, IN_FD};
use core::{ptr, sync::atomic::{AtomicU32, AtomicUsize, Ordering}};

extern "C" {
    fn ddb_surface_scope_active() -> i32;
    fn ddb_surface_egl_acquire(window: Token, out: *mut u32) -> i32;
    fn ddb_surface_egl_release(window: Token);
    fn ddb_surface_egl_post(window: Token, pixels: *mut u8, length: usize) -> i32;
}

static WINDOW: AtomicUsize = AtomicUsize::new(0);
static GENERATION: AtomicU32 = AtomicU32::new(0);
static WIDTH: AtomicU32 = AtomicU32::new(0);
static HEIGHT: AtomicU32 = AtomicU32::new(0);
static PRESENTED: AtomicU32 = AtomicU32::new(0);
static SURFACE: AtomicUsize = AtomicUsize::new(0);
static CONTEXT: AtomicUsize = AtomicUsize::new(0);
// Opaque, non-dereferenceable guest EGL handles. A new scope cannot rebind
// a previous surface or context handle, including after same-generation resize.
// The monotonic lifetime counter is bounded and never wraps.
static NEXT_TOKEN: AtomicUsize = AtomicUsize::new(0x100);

fn fresh_token() -> Option<usize> {
    NEXT_TOKEN.fetch_update(Ordering::Relaxed, Ordering::Relaxed,
        |next| (next < 0x10000).then_some(next + 1)).ok()
}

pub(super) fn scope_active() -> bool { unsafe { ddb_surface_scope_active() == 1 } }

pub(super) fn create_context() -> Token {
    if !scope_active() || SURFACE.load(Ordering::Relaxed) == 0 || CONTEXT.load(Ordering::Relaxed) != 0 {
        return ptr::null_mut();
    }
    let Some(token) = fresh_token() else { return ptr::null_mut(); };
    if ddb_egl_wire(5, 0, 0, 0, 0) != 1 { return ptr::null_mut(); }
    CONTEXT.store(token, Ordering::Relaxed);
    ptr::without_provenance_mut(token)
}

pub(super) fn current_tokens(draw: Token, read: Token, context: Token) -> bool {
    let surface = SURFACE.load(Ordering::Relaxed);
    let current_context = CONTEXT.load(Ordering::Relaxed);
    scope_active() && surface != 0 && current_context != 0 && draw.addr() == surface
        && read.addr() == surface && context.addr() == current_context
}

// Only the scoped owner pthread can observe the current guest binding.
// Persistent native contexts are suspended between admitted Surface calls.
fn current_binding() -> Option<(Token, Token)> {
    if !scope_active() || CURRENT.load(Ordering::Relaxed) != 1 {
        return None;
    }
    let context = CONTEXT.load(Ordering::Relaxed);
    let surface = SURFACE.load(Ordering::Relaxed);
    if context == 0 || surface == 0 { return None; }
    Some((ptr::without_provenance_mut(context), ptr::without_provenance_mut(surface)))
}

#[no_mangle]
pub extern "C" fn eglGetCurrentContext() -> Token {
    current_binding().map_or(ptr::null_mut(), |(context, _)| context)
}

#[no_mangle]
pub extern "C" fn eglGetCurrentSurface(which: i32) -> Token {
    // The supported window profile binds one actual window for draw/read.
    if !matches!(which, 0x3059 | 0x305A) { return ptr::null_mut(); }
    current_binding().map_or(ptr::null_mut(), |(_, surface)| surface)
}

unsafe fn transfer(mut data: *mut u8, mut length: usize, send: bool) -> bool {
    while length != 0 {
        let n = if send { write(OUT_FD, data, length) } else { read(IN_FD, data, length) };
        if n <= 0 || n as usize > length { return false; }
        data = data.add(n as usize);
        length -= n as usize;
    }
    true
}

/// # Safety
/// attrs, if not null, must point to a valid EGL attribute list.
#[no_mangle]
pub unsafe extern "C" fn eglCreateWindowSurface(
    display: Token, config: Token, window: Token, attrs: *const i32,
) -> Token {
    if !scope_active() || display != DISPLAY || config != CONFIG || window.is_null()
        || (!attrs.is_null() && attrs.read() != 0x3038)
        || WINDOW.load(Ordering::Relaxed) != 0 {
        return ptr::null_mut();
    }
    let Some(token) = fresh_token() else { return ptr::null_mut(); };
    let mut geometry = [0u32; 3];
    if ddb_surface_egl_acquire(window, geometry.as_mut_ptr()) != 0 { return ptr::null_mut(); }
    let [generation, width, height] = geometry;
    if generation == 0 || !(1..=128).contains(&width) || !(1..=128).contains(&height)
        || ddb_egl_wire(4, width, height, generation, 0) != 1 {
        ddb_surface_egl_release(window);
        return ptr::null_mut();
    }
    WINDOW.store(window.addr(), Ordering::Relaxed);
    GENERATION.store(generation, Ordering::Relaxed);
    WIDTH.store(width, Ordering::Relaxed);
    HEIGHT.store(height, Ordering::Relaxed);
    PRESENTED.store(0, Ordering::Relaxed);
    SURFACE.store(token, Ordering::Relaxed);
    ptr::without_provenance_mut(token)
}

#[no_mangle]
pub unsafe extern "C" fn eglSwapBuffers(display: Token, surface: Token) -> u32 {
    let window = WINDOW.load(Ordering::Relaxed);
    let generation = GENERATION.load(Ordering::Relaxed);
    let width = WIDTH.load(Ordering::Relaxed);
    let height = HEIGHT.load(Ordering::Relaxed);
    if !scope_active() || display != DISPLAY || surface.is_null() || surface.addr() != SURFACE.load(Ordering::Relaxed) || window == 0 || generation == 0
        || CURRENT.load(Ordering::Relaxed) == 0 || PRESENTED.load(Ordering::Relaxed) >= 3
        || !(1..=128).contains(&width) || !(1..=128).contains(&height) {
        return 0;
    }
    let length = (width * height * 4) as usize;
    let mut pixels = [0u8; 128 * 128 * 4];
    if ddb_egl_wire(10, 0, 0, 0, 0) != 1
        || !transfer(pixels.as_mut_ptr(), length, false)
        || ddb_surface_egl_post(ptr::without_provenance_mut(window), pixels.as_mut_ptr(), length) != 0 {
        return 0;
    }
    let header = [14u32, generation, width, height, length as u32, 0];
    let mut ack = 0u32;
    if !transfer(header.as_ptr() as *mut u8, 24, true)
        || !transfer(pixels.as_mut_ptr(), length, true)
        || !transfer((&mut ack as *mut u32).cast(), 4, false) || ack != 1 {
        return 0;
    }
    PRESENTED.fetch_add(1, Ordering::Relaxed);
    1
}

#[no_mangle]
pub unsafe extern "C" fn eglTerminate(display: Token) -> u32 {
    if !scope_active() { return 0; }
    let window = WINDOW.swap(0, Ordering::Relaxed);
    if display != DISPLAY || window == 0 {
        if window != 0 { WINDOW.store(window, Ordering::Relaxed); }
        return 0;
    }
    CURRENT.store(0, Ordering::Relaxed);
    SURFACE.store(0, Ordering::Relaxed);
    CONTEXT.store(0, Ordering::Relaxed);
    GENERATION.store(0, Ordering::Relaxed);
    WIDTH.store(0, Ordering::Relaxed);
    HEIGHT.store(0, Ordering::Relaxed);
    let ok = ddb_egl_wire(11, 0, 0, 0, 0);
    ddb_surface_egl_release(ptr::without_provenance_mut(window));
    ok
}
