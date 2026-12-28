//! A single headless RGBA_8888 software surface implementing a strict
//! ANativeWindow subset. See the native-window proof README for lifetimes.

#![no_std]

use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::hint::spin_loop;
use core::ptr;
use core::sync::atomic::{AtomicBool, Ordering};

#[repr(C)]
pub struct ANativeWindow {
    _opaque: [u8; 0],
}

#[repr(C)]
pub struct ANativeWindowBuffer {
    pub width: i32,
    pub height: i32,
    pub stride: i32,
    pub format: i32,
    pub bits: *mut c_void,
    pub reserved: [u32; 6],
}

#[repr(C)]
pub struct ARect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

type Window = *mut ANativeWindow;
const MAX_DIMENSION: i32 = 4096;
/// CPU-drawn frames use fixed storage, so `lock` refuses larger windows. GPU
/// rendering never touches that storage.
const MAX_LOCK_DIMENSION: i32 = 128;
const FRAME_CAPACITY: usize = MAX_LOCK_DIMENSION as usize * MAX_LOCK_DIMENSION as usize * 4;
const RGBA8888: i32 = 1;
const INVALID: i32 = -22; // EINVAL
const BUSY: i32 = -16; // EBUSY
const NO_SPACE: i32 = -28; // ENOSPC
const MAX_GENERATION: usize = usize::MAX >> 8;

#[derive(Clone, Copy)]
struct Geometry {
    width: i32,
    height: i32,
}

impl Geometry {
    const EMPTY: Self = Self { width: 0, height: 0 };

    fn valid(width: i32, height: i32) -> Option<Self> {
        if !(1..=MAX_DIMENSION).contains(&width) || !(1..=MAX_DIMENSION).contains(&height) {
            return None;
        }
        Some(Self { width, height })
    }

    fn stride(self) -> i32 {
        (self.width + 3) & !3
    }

    fn byte_len(self) -> usize {
        self.width as usize * self.height as usize * 4
    }
}

struct WindowState {
    generation: usize,
    refs: u32,
    suspended: bool,
    owner: usize,
    base: Geometry,
    current: Geometry,
    posted: Geometry,
    locked: bool,
    sequence: u64,
}

impl WindowState {
    fn matches(&self, window: Window) -> bool {
        self.refs != 0 && token(self.generation) == window
    }
    fn owner_thread(&self) -> bool {
        extern "C" { fn pthread_self() -> usize; }
        self.owner == 0 || self.owner == unsafe { pthread_self() }
    }
    fn valid(&self, window: Window) -> bool {
        self.matches(window) && !self.suspended && self.owner_thread()
    }
}

struct Shared<T>(UnsafeCell<T>);
// SAFETY: state and published bytes are accessed under STATE_LOCK. The
// staging bytes additionally have an external writer only between a
// successful lock and unlockAndPost, governed by ANativeWindow's C ABI.
unsafe impl<T: Send> Sync for Shared<T> {}

static STATE_LOCK: AtomicBool = AtomicBool::new(false);
static STATE: Shared<WindowState> = Shared(UnsafeCell::new(WindowState {
    generation: 0,
    refs: 0,
    suspended: false,
    owner: 0,
    base: Geometry::EMPTY,
    current: Geometry::EMPTY,
    posted: Geometry::EMPTY,
    locked: false,
    sequence: 0,
}));
static STAGING: Shared<[u8; FRAME_CAPACITY]> = Shared(UnsafeCell::new([0; FRAME_CAPACITY]));
static POSTED: Shared<[u8; FRAME_CAPACITY]> = Shared(UnsafeCell::new([0; FRAME_CAPACITY]));

fn with_state<R>(f: impl FnOnce(&mut WindowState) -> R) -> R {
    struct Unlock;
    impl Drop for Unlock {
        fn drop(&mut self) {
            STATE_LOCK.store(false, Ordering::Release);
        }
    }
    while STATE_LOCK.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
        spin_loop();
    }
    let _unlock = Unlock;
    // SAFETY: this reference is scoped to the exclusive state lock.
    f(unsafe { &mut *STATE.0.get() })
}

fn token(generation: usize) -> Window {
    // Low bits 0x57 distinguish these from AConfiguration tokens.
    ptr::without_provenance_mut((generation << 8) | 0x57)
}

fn staging_ptr() -> *mut u8 {
    STAGING.0.get().cast()
}

fn posted_ptr() -> *mut u8 {
    POSTED.0.get().cast()
}

/// DroidBridge's runtime-side factory, not an Android NDK symbol.
#[no_mangle]
pub extern "C" fn ddb_window_create(width: i32, height: i32) -> Window {
    let Some(geometry) = Geometry::valid(width, height) else { return ptr::null_mut() };
    with_state(|state| {
        if state.refs != 0 || state.generation == MAX_GENERATION {
            return ptr::null_mut();
        }
        state.generation += 1;
        state.refs = 1;
        state.suspended = false;
        state.owner = 0;
        state.base = geometry;
        state.current = geometry;
        state.posted = Geometry::EMPTY;
        state.locked = false;
        state.sequence = 0;
        token(state.generation)
    })
}

#[no_mangle]
pub extern "C" fn ANativeWindow_acquire(window: Window) {
    with_state(|state| {
        if state.valid(window) {
            if let Some(next) = state.refs.checked_add(1) {
                state.refs = next;
            }
        }
    });
}

#[no_mangle]
pub extern "C" fn ANativeWindow_release(window: Window) {
    with_state(|state| {
        // Local policy: preserve the final ref until a locked frame has
        // been posted. Callers must release that ref again after posting.
        if state.valid(window) && !(state.locked && state.refs == 1) {
            state.refs -= 1;
        }
    });
}

#[no_mangle]
pub extern "C" fn ANativeWindow_getWidth(window: Window) -> i32 {
    // Android keeps the size readable from any thread while a reference is
    // held. Engines scale touch positions by it outside surface callbacks.
    with_state(|s| if s.matches(window) { s.current.width } else { INVALID })
}

#[no_mangle]
pub extern "C" fn ANativeWindow_getHeight(window: Window) -> i32 {
    with_state(|s| if s.matches(window) { s.current.height } else { INVALID })
}

#[no_mangle]
pub extern "C" fn ANativeWindow_getFormat(window: Window) -> i32 {
    with_state(|s| if s.valid(window) { RGBA8888 } else { INVALID })
}

#[no_mangle]
pub extern "C" fn ANativeWindow_setBuffersGeometry(window: Window, width: i32, height: i32, format: i32) -> i32 {
    if !matches!(format, 0 | RGBA8888) {
        return INVALID;
    }
    with_state(|state| {
        if !state.valid(window) {
            return INVALID;
        }
        if state.locked {
            return BUSY;
        }
        let geometry = if (width, height) == (0, 0) {
            state.base
        } else if let Some(g) = Geometry::valid(width, height) {
            g
        } else {
            return INVALID;
        };
        state.current = geometry;
        0
    })
}

/// # Safety
/// A non-null output must be correctly aligned, exclusively writable for
/// the struct, and non-overlapping with service state or the optional dirty
/// rect. The caller must exclusively use the returned pixel memory until
/// unlockAndPost, and not retain usable access after it. No host-side
/// validation of an arbitrary guest memory mapping is implied.
#[no_mangle]
pub unsafe extern "C" fn ANativeWindow_lock(
    window: Window,
    out: *mut ANativeWindowBuffer,
    dirty: *mut ARect,
) -> i32 {
    if out.is_null() || !out.is_aligned() || (!dirty.is_null() && !dirty.is_aligned()) {
        return INVALID;
    }
    with_state(|state| {
        if !state.valid(window) {
            return INVALID;
        }
        if state.locked {
            return BUSY;
        }
        let g = state.current;
        if g.width > MAX_LOCK_DIMENSION || g.height > MAX_LOCK_DIMENSION {
            return NO_SPACE;
        }
        let stride = g.stride();
        // Clear the entire new staging surface (including padding). No
        // previously posted or released surface contents leak to a caller.
        // SAFETY: no caller holds staging when state.locked is false; all
        // lengths are bounded by the statically allocated backing store.
        unsafe {
            for i in 0..stride as usize * g.height as usize * 4 {
                staging_ptr().add(i).write_volatile(0);
            }
            out.write(ANativeWindowBuffer {
                width: g.width,
                height: g.height,
                stride,
                format: RGBA8888,
                bits: staging_ptr().cast(),
                reserved: [0; 6],
            });
            // Always expand to the full surface; no partial-redraw claim.
            if !dirty.is_null() {
                dirty.write(ARect { left: 0, top: 0, right: g.width, bottom: g.height });
            }
        }
        state.locked = true;
        0
    })
}

/// # Safety
/// The caller must have finished all writes (and reads) through the staging
/// pointer before this function executes. Holding a stale pointer does not
/// grant access to the next frame.
#[no_mangle]
pub unsafe extern "C" fn ANativeWindow_unlockAndPost(window: Window) -> i32 {
    with_state(|state| {
        if !state.valid(window) || !state.locked {
            return INVALID;
        }
        // Stage-to-post copy uses each row's visible bytes only; stride
        // padding must never be presented as pixels.
        let g = state.current;
        let visible = g.width as usize * 4;
        let pitch = g.stride() as usize * 4;
        // SAFETY: staging's C caller surrendered access before posting, and
        // POSTED is exclusively held by this lock. Both ranges are bounded.
        unsafe {
            for row in 0..g.height as usize {
                for col in 0..visible {
                    posted_ptr().add(row * visible + col).write_volatile(
                        staging_ptr().add(row * pitch + col).read_volatile()
                    );
                }
            }
        }
        state.posted = g;
        state.sequence = state.sequence.saturating_add(1);
        state.locked = false;
        0
    })
}

/// DroidBridge readback sequence, zero until the first successful post or
/// for an invalid handle. Not an Android NDK symbol.
#[no_mangle]
pub extern "C" fn ddb_window_posted_sequence(window: Window) -> u64 {
    with_state(|state| if state.valid(window) { state.sequence } else { 0 })
}

/// Copy the last posted tight RGBA bytes, independent of current geometry.
/// Returns byte count, EINVAL if invalid/no post or ENOSPC if too short.
///
/// # Safety
/// A non-null destination must have exclusive valid writable storage for
/// at least the copied bytes, and not overlap the implementation's memory.
#[no_mangle]
pub unsafe extern "C" fn ddb_window_copy_posted(window: Window, dest: *mut u8, capacity: usize) -> i32 {
    if dest.is_null() {
        return INVALID;
    }
    with_state(|state| {
        if !state.valid(window) || state.sequence == 0 {
            return INVALID;
        }
        let bytes = state.posted.byte_len();
        if capacity < bytes {
            return NO_SPACE;
        }
        // SAFETY: source is locked, bounded published-only memory; caller
        // guarantees valid, distinct destination.
        unsafe {
            for i in 0..bytes {
                dest.add(i).write(posted_ptr().add(i).read_volatile());
            }
        }
        bytes as i32
    })
}

/// Trusted runtime-only owner release. Unlike the public ABI this refuses
/// to retire a locked surface or a surface with an outstanding caller/EGL
/// reference. A failed scope is terminated rather than reusing its storage.
#[no_mangle]
pub extern "C" fn ddb_window_release_owner(window: Window) -> i32 {
    with_state(|state| {
        if !state.valid(window) || state.refs != 1 || state.locked {
            return BUSY;
        }
        state.refs = 0;
        state.posted = Geometry::EMPTY;
        state.sequence = 0;
        0
    })
}

/// Trusted persistent lease support (not exported from the app-facing ABI).
#[no_mangle]
pub extern "C" fn ddb_window_bind_owner(window: Window) -> i32 {
    extern "C" { fn pthread_self() -> usize; }
    with_state(|s| {
        if !s.valid(window) || s.refs != 1 || s.owner != 0 { return BUSY; }
        s.owner = unsafe { pthread_self() };
        0
    })
}
#[no_mangle]
pub extern "C" fn ddb_window_suspend(window: Window) -> i32 {
    with_state(|s| {
        if !s.valid(window) || s.owner == 0 || s.refs <= 1 || s.locked { return BUSY; }
        s.suspended = true;
        0
    })
}
#[no_mangle]
pub extern "C" fn ddb_window_resume(window: Window) -> i32 {
    with_state(|s| {
        if !s.matches(window) || !s.suspended || !s.owner_thread() || s.refs <= 1 || s.locked { return BUSY; }
        s.suspended = false;
        0
    })
}
/// The user gave the window another size. The app sees it like any other change
/// of geometry, from the thread that draws or not.
#[no_mangle]
pub extern "C" fn ddb_window_resize(width: i32, height: i32) -> i32 {
    let Some(geometry) = Geometry::valid(width, height) else { return INVALID };
    with_state(|s| {
        if s.refs == 0 { return INVALID; }
        if s.locked { return BUSY; }
        s.base = geometry;
        s.current = geometry;
        0
    })
}
#[no_mangle]
pub extern "C" fn ddb_window_scope_active(window: Window) -> i32 {
    with_state(|s| i32::from(s.valid(window)))
}
