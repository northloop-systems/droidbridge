#![no_std]

//! Native process view of the same authenticated APK asset service as the host.
//! A manager is bound by the runtime to one already-validated guest Java
//! reference. Public handles remain opaque; no host pointers go over the wire.
//! The initial transport is serialized: concurrent/reentrant calls fail closed.

pub mod inherited_pipe;

// The standalone installed libandroid static archive is panic-abort. If an
// unexpected unwind reaches its personality, terminate the isolated guest;
// never let a panic cross the Android API boundary.
#[cfg(installed_asset_lib)]
#[panic_handler]
fn installed_panic(_: &core::panic::PanicInfo<'_>) -> ! {
    extern "C" { fn abort() -> !; }
    unsafe { abort() }
}

#[cfg(installed_asset_lib)]
#[no_mangle]
pub extern "C" fn rust_eh_personality() -> ! {
    extern "C" { fn abort() -> !; }
    unsafe { abort() }
}

use core::{
    cell::UnsafeCell,
    ffi::{c_char, c_void},
    ptr::null_mut,
    sync::atomic::{AtomicBool, Ordering},
};

const MAX_OPEN: usize = 4;
const MAX_PATH: usize = 1017;
const MAX_READ: usize = 128 * 1024;
const MANAGER_KIND: usize = 255;
const MAX_GENERATION: usize = 0x0fff_ffff;
const ABI: u32 = 1;

type Open = unsafe extern "C" fn(*mut c_void, *const u8, usize, i32, *mut u64) -> u32;
type Read = unsafe extern "C" fn(*mut c_void, u32, u64, *mut u8, usize) -> i32;
type Close = unsafe extern "C" fn(*mut c_void, u32) -> i32;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct AssetOps {
    pub version: u32,
    pub open: Option<Open>,
    pub read: Option<Read>,
    pub close: Option<Close>,
}

#[derive(Clone, Copy)]
struct Endpoint {
    context: *mut c_void,
    open: Open,
    read: Read,
    close: Close,
    directories: Option<DirectoryOps>,
}

#[derive(Clone, Copy)]
struct DirectoryOps {
    open: fn(&[u8]) -> Result<u32, ()>,
    next: fn(u32, &mut [u8]) -> Result<usize, ()>,
    rewind: fn(u32) -> bool,
    close: fn(u32) -> bool,
}

#[derive(Clone, Copy)]
struct Slot {
    directory: bool,
    token: usize,
    remote: u32,
    length: u64,
    position: u64,
}

impl Slot {
    const EMPTY: Self = Self { directory: false, token: 0, remote: 0, length: 0, position: 0 };
}

struct Scope {
    active: usize,
    java_asset: *mut c_void,
    java_env: *mut c_void,
    java_owner: usize,
    endpoint: Option<Endpoint>,
    failing: bool,
    generation: usize,
    slots: [Slot; MAX_OPEN],
}

impl Scope {
    const INIT: Self = Self {
        active: 0,
        java_asset: null_mut(),
        java_env: null_mut(),
        java_owner: 0,
        endpoint: None,
        failing: false,
        generation: 0,
        slots: [Slot::EMPTY; MAX_OPEN],
    };

    fn current_java_owner(&self) -> bool {
        extern "C" { fn pthread_self() -> usize; }
        self.java_owner != 0 && self.java_owner == unsafe { pthread_self() }
    }

    fn issue(&mut self, kind: usize) -> Option<usize> {
        if self.generation == MAX_GENERATION { return None; }
        self.generation += 1;
        Some((self.generation << 8) | kind)
    }

    fn lookup(&self, token: *mut c_void, directory: bool) -> Option<usize> {
        let token = token as usize;
        let index = (token & 255).checked_sub(1)?;
        (self.active != 0 && token != 0
            && self.slots.get(index).is_some_and(|slot| slot.token == token && slot.directory == directory)).then_some(index)
    }

    fn slot(&self, token: *mut c_void) -> Option<usize> {
        self.lookup(token, false)
    }
}

// Kept outside Scope so borrowing Scope for another call never invalidates
// a previously returned C string. Only the owning slot writes its buffer.
struct Names(UnsafeCell<[[u8; MAX_PATH + 1]; MAX_OPEN]>);
unsafe impl Sync for Names {}
static NAMES: Names = Names(UnsafeCell::new([[0; MAX_PATH + 1]; MAX_OPEN]));

struct Synchronized {
    busy: AtomicBool,
    scope: UnsafeCell<Scope>,
}

// The sole Scope reference exists inside with_scope while busy is held.
unsafe impl Sync for Synchronized {}

static SHARED: Synchronized = Synchronized { busy: AtomicBool::new(false), scope: UnsafeCell::new(Scope::INIT) };

struct Guard;
impl Drop for Guard {
    fn drop(&mut self) { SHARED.busy.store(false, Ordering::Release); }
}

fn with_scope<T>(operate: impl FnOnce(&mut Scope) -> T) -> Option<T> {
    SHARED.busy.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed).ok()?;
    let _guard = Guard;
    Some(operate(unsafe { &mut *SHARED.scope.get() }))
}

unsafe fn relative<'a>(name: *const c_char, root: bool) -> Option<&'a [u8]> {
    if name.is_null() { return None; }
    let byte = name.cast::<u8>();
    // Android's public ABI requires a caller-provided valid NUL-terminated
    // file name; we still stop at a fixed policy boundary.
    let mut len = 0;
    while len <= MAX_PATH && *byte.add(len) != 0 {
        len += 1;
    }
    if root && len == 0 { return Some(b""); }
    if len == 0 || len > MAX_PATH { return None; }
    let raw = core::slice::from_raw_parts(byte, len);
    let text = core::str::from_utf8(raw).ok()?;
    if text.contains(['\\', ':']) || text.chars().any(char::is_control)
        || text.split('/').count() > 32
        || text.split('/').any(|p| p.is_empty() || p == "." || p == "..") {
        return None;
    }
    Some(raw)
}

/// Internal VM entry. Keep the context, ops implementation and validated Java
/// reference live until detach completes. The reference is an opaque guest
/// JNI handle selected by the runtime, not a guessed object identity.
#[no_mangle]
pub unsafe extern "C" fn ddb_attach_asset_service(
    guest_java_asset: *mut c_void,
    context: *mut c_void,
    ops: *const AssetOps,
) -> *mut c_void {
    attach(null_mut(), guest_java_asset, context, ops, None)
}

unsafe fn attach(guest_java_env: *mut c_void, guest_java_asset: *mut c_void, context: *mut c_void, ops: *const AssetOps,
                 directories: Option<DirectoryOps>) -> *mut c_void {
    let Some(ops) = ops.as_ref() else { return null_mut(); };
    let (Some(open), Some(read), Some(close)) = (ops.open, ops.read, ops.close) else { return null_mut(); };
    if ops.version != ABI || guest_java_asset.is_null() || context.is_null() { return null_mut(); }
    with_scope(|scope| {
        if scope.active != 0 { return null_mut(); }
        let Some(token) = scope.issue(MANAGER_KIND) else { return null_mut(); };
        scope.active = token;
        scope.failing = false;
        scope.java_asset = guest_java_asset;
        scope.java_env = guest_java_env;
        // Only the installed validated JNI reference has an owner thread.
        // Keep old authored proof-only attach (no JNIEnv) unchanged.
        extern "C" { fn pthread_self() -> usize; }
        scope.java_owner = if guest_java_env.is_null() { 0 } else { pthread_self() };
        scope.endpoint = Some(Endpoint { context, open, read, close, directories });
        token as *mut c_void
    }).unwrap_or(null_mut())
}

enum Detach {
    NotRevoked,
    Revoked(bool),
}

unsafe fn detach_asset_service(manager: *mut c_void) -> Detach {
    with_scope(|scope| {
        let Some(endpoint) = scope.endpoint else { return Detach::NotRevoked; };
        if manager as usize != scope.active { return Detach::NotRevoked; }
        let mut success = !scope.failing;
        for slot in &mut scope.slots {
            if slot.token != 0 {
                if !endpoint.release(slot) { success = false; }
                *slot = Slot::EMPTY;
            }
        }
        scope.active = 0;
        scope.java_asset = null_mut();
        scope.java_env = null_mut();
        scope.java_owner = 0;
        scope.endpoint = None;
        scope.failing = false;
        Detach::Revoked(success)
    }).unwrap_or(Detach::NotRevoked)
}

fn binding_matches(manager: *mut c_void, env: *mut c_void, java_asset: *mut c_void) -> bool {
    with_scope(|scope| scope.active != 0 && scope.active == manager as usize
        && !env.is_null() && !java_asset.is_null() && scope.java_env == env && scope.java_asset == java_asset && scope.current_java_owner())
        .unwrap_or(false)
}

#[no_mangle]
pub unsafe extern "C" fn ddb_detach_asset_service(manager: *mut c_void) -> i32 {
    if matches!(detach_asset_service(manager), Detach::Revoked(true)) { 0 } else { -1 }
}

#[no_mangle]
pub extern "C" fn AAssetManager_fromJava(env: *mut c_void, java_asset: *mut c_void) -> *mut c_void {
    if env.is_null() || java_asset.is_null() { return null_mut(); }
    with_scope(|scope| {
        if scope.active != 0 && !scope.failing && scope.java_asset == java_asset
            && (scope.java_env.is_null() || (scope.java_env == env && scope.current_java_owner())) {
            scope.active as *mut c_void
        } else {
            null_mut()
        }
    }).unwrap_or(null_mut())
}

#[no_mangle]
pub unsafe extern "C" fn AAssetManager_open(manager: *mut c_void, name: *const c_char, mode: i32) -> *mut c_void {
    open_handle(manager, name, Some(mode))
}

#[no_mangle]
pub unsafe extern "C" fn AAssetManager_openDir(manager: *mut c_void, name: *const c_char) -> *mut c_void {
    open_handle(manager, name, None)
}

unsafe fn open_handle(manager: *mut c_void, name: *const c_char, mode: Option<i32>) -> *mut c_void {
    let directory = mode.is_none();
    if mode.is_some_and(|m| !(0..=3).contains(&m)) { return null_mut(); }
    let Some(name) = relative(name, directory) else { return null_mut(); };
    with_scope(|scope| {
        if scope.active == 0 || manager as usize != scope.active || scope.failing { return null_mut(); }
        let Some(endpoint) = scope.endpoint else { return null_mut(); };
        let Some(i) = scope.slots.iter().position(|slot| slot.token == 0) else { return null_mut(); };
        let Some(token) = scope.issue(i + 1) else { return null_mut(); };
        let mut length = 0u64;
        let remote = if let Some(mode) = mode {
            (endpoint.open)(endpoint.context, name.as_ptr(), name.len(), mode, &mut length)
        } else {
            let Some(ops) = endpoint.directories else { return null_mut(); };
            let Ok(id) = (ops.open)(name) else {
                scope.failing = true;
                return null_mut();
            };
            id
        };
        if remote == 0 { return null_mut(); }
        if length > i64::MAX as u64 || scope.slots.iter().any(|slot| slot.remote == remote) {
            scope.failing = true;
            // A duplicated live backend handle is protocol corruption; don't
            // close it early because that could invalidate its original owner.
            return null_mut();
        }
        scope.slots[i] = Slot { directory, token, remote, length, position: 0 };
        token as *mut c_void
    }).unwrap_or(null_mut())
}

#[no_mangle]
pub unsafe extern "C" fn AAsset_read(asset: *mut c_void, output: *mut c_void, count: usize) -> i32 {
    if count != 0 && output.is_null() { return -1; }
    with_scope(|scope| {
        let Some(i) = scope.slot(asset) else { return -1; };
        let Some(endpoint) = scope.endpoint else { return -1; };
        if scope.failing { return -1; }
        let slot = &mut scope.slots[i];
        let amount = count.min(MAX_READ).min((slot.length - slot.position) as usize);
        if amount == 0 { return 0; }
        let got = (endpoint.read)(endpoint.context, slot.remote, slot.position, output.cast(), amount);
        if got <= 0 || got as usize > amount {
            scope.failing = true;
            return -1;
        }
        slot.position += got as u64;
        got
    }).unwrap_or(-1)
}

#[no_mangle]
pub extern "C" fn AAsset_seek64(asset: *mut c_void, offset: i64, whence: i32) -> i64 {
    with_scope(|scope| {
        let Some(i) = scope.slot(asset) else { return -1; };
        let slot = &mut scope.slots[i];
        if scope.failing { return -1; }
        let origin = match whence { 0 => 0, 1 => slot.position, 2 => slot.length, _ => return -1 };
        let Some(next) = origin.checked_add_signed(offset) else { return -1; };
        if next > slot.length { return -1; }
        slot.position = next;
        next as i64
    }).unwrap_or(-1)
}

// DDB exposes the ARM64/64-bit Android NDK off_t ABI.
#[no_mangle]
pub extern "C" fn AAsset_seek(asset: *mut c_void, offset: i64, whence: i32) -> i64 {
    AAsset_seek64(asset, offset, whence)
}

#[no_mangle]
pub extern "C" fn AAsset_getLength64(asset: *mut c_void) -> i64 {
    with_scope(|scope| scope.slot(asset).map_or(-1, |i| scope.slots[i].length as i64)).unwrap_or(-1)
}

#[no_mangle]
pub extern "C" fn AAsset_getLength(asset: *mut c_void) -> i64 { AAsset_getLength64(asset) }

#[no_mangle]
pub extern "C" fn AAsset_getRemainingLength64(asset: *mut c_void) -> i64 {
    with_scope(|scope| scope.slot(asset).map_or(-1, |i| {
        let slot = &scope.slots[i];
        (slot.length - slot.position) as i64
    })).unwrap_or(-1)
}

#[no_mangle]
pub extern "C" fn AAsset_getRemainingLength(asset: *mut c_void) -> i64 { AAsset_getRemainingLength64(asset) }

#[no_mangle]
pub unsafe extern "C" fn AAsset_close(asset: *mut c_void) {
    close_handle(asset, false);
}

#[no_mangle]
pub unsafe extern "C" fn AAssetDir_close(dir: *mut c_void) {
    close_handle(dir, true);
}

impl Endpoint {
    unsafe fn release(self, slot: &Slot) -> bool {
        if slot.directory {
            self.directories.is_some_and(|ops| (ops.close)(slot.remote))
        } else {
            (self.close)(self.context, slot.remote) == 0
        }
    }
}

unsafe fn close_handle(asset: *mut c_void, directory: bool) {
    let _ = with_scope(|scope| {
        let Some(i) = scope.lookup(asset, directory) else { return; };
        let Some(endpoint) = scope.endpoint else { return; };
        let slot = core::mem::replace(&mut scope.slots[i], Slot::EMPTY);
        if !endpoint.release(&slot) { scope.failing = true; }
    });
}

#[no_mangle]
pub extern "C" fn AAsset_getBuffer(_: *mut c_void) -> *const c_void { core::ptr::null() }

#[no_mangle]
pub extern "C" fn AAsset_isAllocated(_: *mut c_void) -> i32 { 0 }

#[no_mangle]
pub extern "C" fn AAsset_openFileDescriptor64(_: *mut c_void, _: *mut i64, _: *mut i64) -> i32 { -1 }

#[no_mangle]
pub extern "C" fn AAsset_openFileDescriptor(asset: *mut c_void, start: *mut i64, length: *mut i64) -> i32 {
    AAsset_openFileDescriptor64(asset, start, length)
}

#[no_mangle]
pub extern "C" fn AAssetDir_rewind(dir: *mut c_void) {
    let _ = with_scope(|scope| {
        if scope.failing { return; }
        let Some(i) = scope.lookup(dir, true) else { return; };
        let Some(ops) = scope.endpoint.and_then(|e| e.directories) else { return; };
        if !(ops.rewind)(scope.slots[i].remote) { scope.failing = true; }
    });
}

#[no_mangle]
pub unsafe extern "C" fn AAssetDir_getNextFileName(dir: *mut c_void) -> *const c_char {
    with_scope(|scope| {
        if scope.failing { return None; }
        let i = scope.lookup(dir, true)?;
        let ops = scope.endpoint?.directories?;
        let buffer = &mut (*NAMES.0.get())[i];
        match (ops.next)(scope.slots[i].remote, &mut buffer[..MAX_PATH]) {
            Ok(0) => None,
            Ok(n) if n <= MAX_PATH => {
                buffer[n] = 0;
                Some(buffer.as_ptr().cast())
            }
            _ => {
                scope.failing = true;
                None
            }
        }
    }).flatten().unwrap_or(core::ptr::null())
}
