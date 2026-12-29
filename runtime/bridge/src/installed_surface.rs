//! One call-scoped native window backed by an actual managed Surface receipt.
#![no_std]
use core::{cell::UnsafeCell, ffi::c_void, hint::spin_loop, ptr, sync::atomic::{AtomicBool, Ordering}};

type Handle = *mut c_void;

extern "C" {
    fn ddb_window_create(width: i32, height: i32) -> Handle;
    fn ddb_window_release_owner(window: Handle) -> i32;
    fn ddb_window_bind_owner(window: Handle) -> i32;
    fn ddb_window_suspend(window: Handle) -> i32;
    fn ddb_window_resume(window: Handle) -> i32;
    fn ddb_window_scope_active(window: Handle) -> i32;
    fn ANativeWindow_acquire(window: Handle);
}

#[derive(Clone, Copy)]
struct Scope {
    env: usize,
    surface: usize,
    generation: u32,
    width: i32,
    height: i32,
    window: usize,
}
impl Scope {
    const EMPTY: Self = Self { env: 0, surface: 0, generation: 0, width: 0, height: 0, window: 0 };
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

/// Called before the app gets a Surface: a new one, or the one that it still has.
/// The reference is only valid during the call, the generation and size say which it is.
#[no_mangle]
pub extern "C" fn ddb_surface_persistent_begin(
    env: Handle, surface: Handle, generation: u32, width: i32, height: i32,
) -> i32 {
    if env.is_null() || surface.is_null() || generation == 0
        || !(1..=2048).contains(&width) || !(1..=2048).contains(&height) { return -1; }
    scoped(|s| {
        if s.window != 0 {
            if s.env != 0 || s.generation != generation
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
            window: window.addr() };
        0
    })
}

/// 0 = the app still holds the window, 1 = it has let go of it, negative = an
/// error. The reference to the Surface ends here.
#[no_mangle]
pub extern "C" fn ddb_surface_persistent_end(env: Handle, surface: Handle) -> i32 {
    scoped(|s| {
        if s.window == 0 || s.env == 0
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
