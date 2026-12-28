//! A patch for one app, supplied by its launcher as `patch.so` in the live
//! directory. DroidBridge itself changes no app. docs/patches.md describes the
//! interface. Everything here runs on the app's main thread, between frames.
use super::{diag_text, dlopen, dlsym, Handle};
use core::{ffi::{c_char, CStr}, mem::transmute, ptr};

const VERSION: usize = 1;
/// What a patch can use.
#[repr(C)]
struct Host {
    version: usize,
    /// A symbol of one of the app's libraries, or null.
    find: unsafe extern "C" fn(library: *const c_char, name: *const c_char) -> Handle,
    log: unsafe extern "C" fn(text: *const c_char),
    /// Whether the launcher was given `--option NAME`.
    option: unsafe extern "C" fn(name: *const c_char) -> i32,
}
static HOST: Host = Host { version: VERSION, find, log, option };

type Frame = unsafe extern "C" fn();
type Key = unsafe extern "C" fn(code: i32, meta: i32, typing: i32) -> i32;
type Resize = unsafe extern "C" fn(width: i32, height: i32);
type Output = unsafe extern "C" fn(to: *mut u8, room: usize) -> usize;
type Submit = unsafe extern "C" fn() -> i32;
static mut LOADED: bool = false;
static mut FRAME: Option<Frame> = None;
static mut KEY: Option<Key> = None;
static mut RESIZE: Option<Resize> = None;
static mut SUBMIT: Option<Submit> = None;
static mut OUTPUT: Option<Output> = None;

unsafe extern "C" fn log(text: *const c_char) { diag_text(text); }
/// `before`, `name` and `after` as one C string.
unsafe fn join<'a>(out: &'a mut [u8; 256], before: &[u8], name: *const c_char, after: &[u8]) -> Option<&'a CStr> {
    if name.is_null() { return None; }
    let name = CStr::from_ptr(name).to_bytes();
    if name.is_empty() || name.contains(&b'/') || before.len() + name.len() + after.len() >= out.len() { return None; }
    let mut at = 0;
    for part in [before, name, after, b"\0"] {
        out[at..at + part.len()].copy_from_slice(part);
        at += part.len();
    }
    CStr::from_bytes_with_nul(&out[..at]).ok()
}
unsafe fn exists(path: &CStr) -> bool {
    extern "C" { fn access(path: *const c_char, mode: i32) -> i32; }
    access(path.as_ptr(), 4) == 0
}
/// Where the guest has the app's library NAME, as in libNAME.so, if it has it.
pub(super) unsafe fn library(name: *const c_char) -> Option<Handle> {
    let mut path = [0; 256];
    let path = join(&mut path, b"/fixture/lib", name, b".so").filter(|p| exists(p))?;
    super::intern_ascii(path.as_ptr())
}
unsafe extern "C" fn find(name: *const c_char, symbol: *const c_char) -> Handle {
    let mut path = [0; 256];
    let Some(path) = join(&mut path, b"/fixture/", name, b"") else { return ptr::null_mut(); };
    let module = dlopen(path.as_ptr().cast(), 2);
    if module.is_null() || symbol.is_null() { ptr::null_mut() } else { dlsym(module, symbol.cast()) }
}
unsafe extern "C" fn option(name: *const c_char) -> i32 {
    let mut path = [0; 256];
    i32::from(join(&mut path, b"/ddb-live/option-", name, b"").is_some_and(|p| exists(p)))
}

unsafe fn load() {
    if !exists(c"/ddb-live/patch.so") { return; }
    let module = dlopen(c"/ddb-live/patch.so".as_ptr().cast(), 2);
    let symbol = |name: &CStr| if module.is_null() { module } else { dlsym(module, name.as_ptr().cast()) };
    let start = symbol(c"ddb_patch_start");
    if start.is_null() || transmute::<Handle, unsafe extern "C" fn(*const Host) -> i32>(start)(&HOST) == 0 {
        diag_text(c"the app's patch does not load".as_ptr());
        return;
    }
    // Each of these is optional; a null pointer becomes None.
    FRAME = transmute::<Handle, Option<Frame>>(symbol(c"ddb_patch_frame"));
    KEY = transmute::<Handle, Option<Key>>(symbol(c"ddb_patch_key"));
    SUBMIT = transmute::<Handle, Option<Submit>>(symbol(c"ddb_patch_submit"));
    RESIZE = transmute::<Handle, Option<Resize>>(symbol(c"ddb_patch_resize"));
    OUTPUT = transmute::<Handle, Option<Output>>(symbol(c"ddb_patch_output"));
    diag_text(c"the app's patch is loaded".as_ptr());
}
/// Before each frame.
pub(super) unsafe fn frame() {
    if !LOADED { LOADED = true; load(); }
    if let Some(frame) = FRAME { frame(); }
    if let Some(output) = OUTPUT { send(output); }
}
/// Pass on what the patch has to say. The app never waits: while nobody takes
/// the last piece, the patch is not asked for another.
unsafe fn send(output: Output) {
    extern "C" { fn open(path: *const c_char, flags: i32, ...) -> i32; fn write(fd: i32, from: *const u8, size: usize) -> isize; }
    static mut PIPE: i32 = -1;
    static mut PIECE: [u8; 1 << 14] = [0; 1 << 14];
    static mut LEFT: core::ops::Range<usize> = 0..0;
    if PIPE == -2 { return; }
    if PIPE == -1 {
        PIPE = open(c"/ddb-live/output".as_ptr(), 0o2004002); // O_CLOEXEC|O_NONBLOCK|O_RDWR
        if PIPE < 0 { PIPE = -2; return; }
    }
    let piece = &mut *ptr::addr_of_mut!(PIECE);
    if LEFT.start == LEFT.end { LEFT = 0..output(piece.as_mut_ptr(), piece.len()).min(piece.len()); }
    if LEFT.start == LEFT.end { return; }
    let sent = write(PIPE, piece.as_ptr().add(LEFT.start), LEFT.end - LEFT.start);
    if sent > 0 { LEFT.start += sent as usize; }
}
/// A key was pressed. Returns true if the app should not see it.
pub(super) unsafe fn key(code: i32, meta: i32, typing: bool) -> bool { KEY.is_some_and(|key| key(code, meta, i32::from(typing)) != 0) }
/// The user gave the window another size.
/// Only a patch can make an app draw at another size, so without one the window
/// that the app sees keeps its size and the viewer scales the picture.
pub(super) unsafe fn resize(width: i32, height: i32) {
    let Some(resize) = RESIZE else { return; };
    let module = dlopen(b"/fixture/libandroid.so\0".as_ptr(), 2);
    let window = if module.is_null() { module } else { dlsym(module, b"ddb_window_resize\0".as_ptr()) };
    if window.is_null() || transmute::<Handle, unsafe extern "C" fn(i32, i32) -> i32>(window)(width, height) != 0 { return; }
    resize(width, height);
}
/// Enter was pressed in a text field, and the app has the text. Returns true
/// if the field should stay open for more.
pub(super) unsafe fn submit() -> bool { SUBMIT.is_some_and(|submit| submit() != 0) }
