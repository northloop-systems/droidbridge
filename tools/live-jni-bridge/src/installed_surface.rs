//! One call-scoped native window backed by an actual managed Surface receipt.
//! Host owns generation/dimensions and independently gates renderer records.
#![no_std]
use core::{cell::UnsafeCell, ffi::c_void, hint::spin_loop, ptr, sync::atomic::{AtomicBool, Ordering}};

type Handle = *mut c_void;

#[repr(C)]
struct Buffer {
    width: i32,
    height: i32,
    stride: i32,
    format: i32,
    bits: Handle,
    reserved: [u32; 6],
}

extern "C" {
    fn ddb_window_create(width: i32, height: i32) -> Handle;
    fn ddb_window_release_owner(window: Handle) -> i32;
    fn ddb_window_bind_owner(window: Handle) -> i32;
    fn ddb_window_suspend(window: Handle) -> i32;
    fn ddb_window_resume(window: Handle) -> i32;
    fn ddb_window_scope_active(window: Handle) -> i32;
    fn ANativeWindow_acquire(window: Handle);
    fn ANativeWindow_release(window: Handle);
    fn ANativeWindow_getWidth(window: Handle) -> i32;
    fn ANativeWindow_getHeight(window: Handle) -> i32;
    fn ANativeWindow_lock(window: Handle, out: *mut Buffer, dirty: Handle) -> i32;
    fn ANativeWindow_unlockAndPost(window: Handle) -> i32;
    fn ddb_window_copy_posted(window: Handle, dest: *mut u8, cap: usize) -> i32;
}

#[derive(Clone, Copy)]
struct Scope {
    env: usize,
    surface: usize,
    generation: u32,
    width: i32,
    height: i32,
    window: usize,
    posted: bool,
    persistent: bool,
}
impl Scope {
    const EMPTY: Self = Self { env: 0, surface: 0, generation: 0, width: 0, height: 0, window: 0, posted: false, persistent: false };
}

struct Shared(UnsafeCell<Scope>);
unsafe impl Sync for Shared {}
static SCOPE: Shared = Shared(UnsafeCell::new(Scope::EMPTY));
static LOCK: AtomicBool = AtomicBool::new(false);

fn scoped<T>(f: impl FnOnce(&mut Scope) -> T) -> T {
    struct Unlock;
    impl Drop for Unlock { fn drop(&mut self) { LOCK.store(false, Ordering::Release); } }
    while LOCK.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() { spin_loop(); }
    let _unlock = Unlock;
    f(unsafe { &mut *SCOPE.0.get() })
}

/// Trusted worker entry after the host has validated the exact live managed
/// Surface reference. No host pointer crosses the transport.
#[no_mangle]
pub extern "C" fn ddb_surface_scope_begin(
    env: Handle, surface: Handle, generation: u32, width: i32, height: i32,
) -> i32 {
    if env.is_null() || surface.is_null() || generation == 0
        || !(1..=128).contains(&width) || !(1..=128).contains(&height) {
        return -1;
    }
    scoped(|s| {
        if s.window != 0 { return -1; }
        let window = unsafe { ddb_window_create(width, height) };
        if window.is_null() { return -1; }
        if unsafe { ddb_window_bind_owner(window) } != 0 {
            let _ = unsafe { ddb_window_release_owner(window) };
            return -1;
        }
        *s = Scope { env: env.addr(), surface: surface.addr(), generation, width, height, window: window.addr(), posted: false, persistent: false };
        0
    })
}

/// Trusted worker exit. A live app or EGL reference (or locked buffer)
/// prevents reuse and aborts the whole guest session. A scope with no
/// completed EGL post is retired but returns -2: the trusted worker must
/// exit before sending a scalar result, releasing the blocked renderer pipe.
#[no_mangle]
pub extern "C" fn ddb_surface_scope_end(env: Handle, surface: Handle) -> i32 {
    scoped(|s| {
        if s.persistent || s.window == 0 || env.addr() != s.env || surface.addr() != s.surface { return -1; }
        let window = ptr::without_provenance_mut(s.window);
        if unsafe { ddb_window_release_owner(window) } != 0 { return -1; }
        let posted = s.posted;
        *s = Scope::EMPTY;
        if posted { 0 } else { -2 }
    })
}

#[no_mangle]
pub extern "C" fn ANativeWindow_fromSurface(env: Handle, surface: Handle) -> Handle {
    scoped(|s| {
        if s.window == 0 || s.env == 0 || env.addr() != s.env || surface.addr() != s.surface { return ptr::null_mut(); }
        let window = ptr::without_provenance_mut(s.window);
        // A void public acquire silently refuses a copied token on a
        // foreign pthread. Never return an apparently acquired capability.
        if unsafe { ddb_window_scope_active(window) } != 1 { return ptr::null_mut(); }
        unsafe { ANativeWindow_acquire(window) };
        window
    })
}

/// Installed headless EGL takes its own ANativeWindow reference. Its dimensions
/// and generation come from the scoped managed receipt, not from guest args.
/// # Safety
/// out must be valid writable storage for three u32 words.
#[no_mangle]
pub unsafe extern "C" fn ddb_surface_egl_acquire(window: Handle, out: *mut u32) -> i32 {
    if out.is_null() || !out.is_aligned() { return -1; }
    scoped(|s| {
        if s.window == 0 || s.env == 0 || window.addr() != s.window
            || ANativeWindow_getWidth(window) != s.width || ANativeWindow_getHeight(window) != s.height {
            return -1;
        }
        ANativeWindow_acquire(window);
        out.write(s.generation);
        out.add(1).write(s.width as u32);
        out.add(2).write(s.height as u32);
        0
    })
}

#[no_mangle]
pub extern "C" fn ddb_surface_egl_release(window: Handle) {
    scoped(|s| {
        if s.window != 0 && s.env != 0 && window.addr() == s.window {
            unsafe { ANativeWindow_release(window) };
        }
    });
}

/// Copy the real host Mesa readback into the backed native window and replace
/// the caller's buffer with the actual posted tight pixels. The supervisor
/// compares that byte sequence to the independently retained Mesa frame.
/// # Safety
/// pixels must be exclusively valid writable memory for length bytes.
#[no_mangle]
pub unsafe extern "C" fn ddb_surface_egl_post(window: Handle, pixels: *mut u8, length: usize) -> i32 {
    if pixels.is_null() { return -1; }
    scoped(|s| {
        if s.window == 0 || s.env == 0 || window.addr() != s.window
            || ANativeWindow_getWidth(window) != s.width || ANativeWindow_getHeight(window) != s.height {
            return -1;
        }
        let width = s.width as usize;
        let height = s.height as usize;
        let tight = width * 4;
        if length != tight * height { return -1; }
        let mut out = core::mem::MaybeUninit::<Buffer>::uninit();
        if ANativeWindow_lock(window, out.as_mut_ptr(), ptr::null_mut()) != 0 { return -1; }
        let out = out.assume_init();
        if out.width != s.width || out.height != s.height || out.format != 1 || out.bits.is_null()
            || out.stride < out.width || out.stride > 128 {
            // The guest must abort, not expose a partially posted frame.
            return -1;
        }
        for row in 0..height {
            ptr::copy_nonoverlapping(pixels.add(row * tight),
                out.bits.cast::<u8>().add(row * out.stride as usize * 4), tight);
        }
        if ANativeWindow_unlockAndPost(window) != 0 { return -1; }
        if ddb_window_copy_posted(window, pixels, length) != length as i32 { return -1; }
        s.posted = true;
        0
    })
}

/// The only persistent admission route: same live host-managed generation
/// and geometry, actual guest owner thread, fresh call-local JNI reference.
#[no_mangle]
pub extern "C" fn ddb_surface_persistent_begin(
    env: Handle, surface: Handle, generation: u32, width: i32, height: i32,
) -> i32 {
    if env.is_null() || surface.is_null() || generation == 0
        || !(1..=128).contains(&width) || !(1..=128).contains(&height) { return -1; }
    scoped(|s| {
        if s.window != 0 {
            if !s.persistent || s.env != 0 || s.generation != generation
                || s.width != width || s.height != height
                || unsafe { ddb_window_resume(ptr::without_provenance_mut(s.window)) } != 0 {
                return -1;
            }
            s.env = env.addr();
            s.surface = surface.addr();
            return 0;
        }
        let window = unsafe { ddb_window_create(width, height) };
        if window.is_null() { return -1; }
        if unsafe { ddb_window_bind_owner(window) } != 0 {
            let _ = unsafe { ddb_window_release_owner(window) };
            return -1;
        }
        *s = Scope { env: env.addr(), surface: surface.addr(), generation, width, height,
            window: window.addr(), posted: false, persistent: true };
        0
    })
}

/// 0 = live lease suspended, 1 = all app/EGL references actually released,
/// negative = invalid/locked owner. The host independently checks matching
/// retained/retired EGL lifecycle. All local references expire here.
#[no_mangle]
pub extern "C" fn ddb_surface_persistent_end(env: Handle, surface: Handle) -> i32 {
    scoped(|s| {
        if !s.persistent || s.window == 0 || s.env == 0
            || s.env != env.addr() || s.surface != surface.addr() { return -1; }
        let window = ptr::without_provenance_mut(s.window);
        if unsafe { ddb_window_release_owner(window) } == 0 {
            *s = Scope::EMPTY;
            return 1;
        }
        if unsafe { ddb_window_suspend(window) } != 0 { return -1; }
        s.env = 0;
        s.surface = 0;
        0
    })
}

#[no_mangle]
pub extern "C" fn ddb_surface_persistent_finish() -> i32 {
    scoped(|s| if s.window == 0 { 0 } else { -1 })
}

#[no_mangle]
pub extern "C" fn ddb_surface_scope_active() -> i32 {
    scoped(|s| {
        if s.window == 0 || s.env == 0 { return 0; }
        unsafe { ddb_window_scope_active(ptr::without_provenance_mut(s.window)) }
    })
}
