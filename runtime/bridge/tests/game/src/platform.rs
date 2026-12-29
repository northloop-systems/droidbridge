//! The other libraries: the window, the Android and sound libraries, and a patch.
use ddb_fixture_jni::{Handle, Vm};
use crate::see;
use std::{collections::VecDeque, ffi::{c_char, CStr}, ptr::null_mut, sync::{atomic::{AtomicI32, AtomicPtr, Ordering}, Mutex}};

pub static MACHINE: AtomicPtr<Vm> = AtomicPtr::new(null_mut());

/// What the window has to tell: an action and two values as raw bits.
pub static EVENTS: Mutex<VecDeque<(i32, u32, u32)>> = Mutex::new(VecDeque::new());
#[no_mangle]
unsafe extern "C" fn ddb_pointer_next(action: *mut i32, x: *mut u32, y: *mut u32) -> i32 {
    let Some(event) = EVENTS.lock().unwrap().pop_front() else { return 0 };
    (*action, *x, *y) = event;
    1
}

#[no_mangle]
extern "C" fn ddb_surface_persistent_begin(_: Handle, _: Handle, generation: u32, width: i32, height: i32) -> i32 { see(format!("window {generation} {width}x{height}")); 0 }
#[no_mangle]
extern "C" fn ddb_surface_persistent_end(_: Handle, _: Handle) -> i32 { 1 }
#[no_mangle]
extern "C" fn ddb_surface_persistent_finish() -> i32 { 0 }
#[no_mangle]
extern "C" fn ddb_installed_asset_session_start() -> i32 { 0 }
#[no_mangle]
extern "C" fn ddb_installed_asset_scope_begin(_: Handle, _: Handle) -> i32 { 0 }
#[no_mangle]
extern "C" fn ddb_installed_asset_scope_end(_: Handle, _: Handle) -> i32 { 0 }
#[no_mangle]
extern "C" fn ddb_installed_asset_session_end() -> i32 { 0 }
#[no_mangle]
extern "C" fn ddb_installed_audio_start() -> i32 { 0 }
#[no_mangle]
extern "C" fn ddb_installed_audio_finish() -> i32 { 0 }
#[no_mangle]
extern "C" fn ddb_window_resize(width: i32, height: i32) -> i32 { see(format!("resized {width}x{height}")); 0 }

/// Answers of the sound engine: rate, frames in a block, -, mixing, channels.
pub static MIXER: [AtomicI32; 5] = [const { AtomicI32::new(0) }; 5];
pub unsafe extern "system" fn mixer_info(_: Handle, _: Handle, question: i32) -> i32 { MIXER[question as usize].load(Ordering::Relaxed) }
/// Writes one block, whose samples count up.
pub unsafe extern "system" fn mix(env: *mut *const Handle, _: Handle, buffer: Handle) -> i32 {
    // GetDirectBufferAddress is the only function that this may use.
    let address: unsafe extern "system" fn(*mut *const Handle, Handle) -> *mut u8 = std::mem::transmute((*env).add(230).read());
    let samples = address(env, buffer);
    let size = 2 * MIXER[1].load(Ordering::Relaxed) * MIXER[4].load(Ordering::Relaxed);
    for i in 0..size as usize { samples.add(i).write(i as u8); }
    0
}

/// The start of what a patch gets, as docs/patches.md describes it.
#[repr(C)]
struct Host {
    version: usize,
    find: unsafe extern "C" fn(*const c_char, *const c_char) -> Handle,
    log: unsafe extern "C" fn(*const c_char),
    option: unsafe extern "C" fn(*const c_char) -> i32,
}
#[no_mangle]
unsafe extern "C" fn ddb_patch_start(host: *const Host) -> i32 {
    let host = &*host;
    (host.log)(c"hello from the patch".as_ptr());
    let found = |library: &CStr, name: &CStr| !(host.find)(library.as_ptr(), name.as_ptr()).is_null();
    see(format!("patch {} {} {} {} {}", host.version, found(c"libandroid.so", c"ddb_window_resize"), found(c"libandroid.so", c"nothing"), found(c"../libandroid.so", c"ddb_window_resize"), found(c"libnone.so", c"x")));
    see(format!("options {} {} {}", (host.option)(c"fast".as_ptr()), (host.option)(c"slow".as_ptr()), (host.option)(c"".as_ptr())));
    i32::from((host.option)(c"broken".as_ptr()) == 0)
}
#[no_mangle]
extern "C" fn ddb_patch_frame() { static FRAMES: AtomicI32 = AtomicI32::new(0); if FRAMES.fetch_add(1, Ordering::Relaxed) == 0 { see("first patched frame"); } }
/// Takes F1, and everything typed into a field with Ctrl held.
#[no_mangle]
extern "C" fn ddb_patch_key(code: i32, meta: i32, typing: i32) -> i32 { see(format!("patch key {code} {meta:#x} {typing}")); i32::from(code == 131 || code == 111 && typing != 0 && meta == 1) }
#[no_mangle]
extern "C" fn ddb_patch_resize(width: i32, height: i32) { see(format!("patch resize {width}x{height}")); }
/// Keeps the field open once.
#[no_mangle]
extern "C" fn ddb_patch_submit() -> i32 { static TIMES: AtomicI32 = AtomicI32::new(0); see("patch submit"); i32::from(TIMES.fetch_add(1, Ordering::Relaxed) == 0) }
#[no_mangle]
unsafe extern "C" fn ddb_patch_output(to: *mut u8, room: usize) -> usize {
    static TIMES: AtomicI32 = AtomicI32::new(0);
    let text: &[u8] = match TIMES.fetch_add(1, Ordering::Relaxed) { 0 => b"one\n", 1 => b"two\n", _ => b"" };
    assert!(room >= 1 << 14);
    to.copy_from_nonoverlapping(text.as_ptr(), text.len());
    text.len()
}
