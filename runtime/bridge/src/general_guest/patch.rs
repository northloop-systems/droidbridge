//! A patch for one app, supplied by its launcher as `patch.so` in the live
//! directory. DroidBridge itself changes no app. docs/patches.md describes the
//! interface. Everything here runs on the app's main thread, between frames.
use super::{diag_text, Handle};
use core::{ffi::{c_char, CStr}, mem::transmute, ops::Range, ptr::{self, NonNull}};
use ddb_system::{exists, File, Library, Mutex, Once};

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
/// What the patch has of the functions it can have.
#[derive(Default)]
struct Patch { frame: Option<Frame>, key: Option<Key>, resize: Option<Resize>, submit: Option<Submit>, output: Option<Output> }
/// Set before the first frame. Without a patch it is empty.
static PATCH: Once<Patch> = Once::new();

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
/// Where the guest has the app's library NAME, as in libNAME.so, if it has it.
pub(super) unsafe fn library(name: *const c_char) -> Option<Handle> {
    let mut path = [0; 256];
    let path = join(&mut path, b"/fixture/lib", name, b".so").filter(|p| exists(p))?;
    super::intern_ascii(path.as_ptr())
}
unsafe extern "C" fn find(name: *const c_char, symbol: *const c_char) -> Handle {
    let mut path = [0; 256];
    let Some(path) = join(&mut path, b"/fixture/", name, b"") else { return ptr::null_mut(); };
    if symbol.is_null() { return ptr::null_mut(); }
    Library::open(path).and_then(|l| l.symbol(CStr::from_ptr(symbol))).map_or(ptr::null_mut(), NonNull::as_ptr)
}
unsafe extern "C" fn option(name: *const c_char) -> i32 {
    let mut path = [0; 256];
    i32::from(join(&mut path, b"/ddb-live/option-", name, b"").is_some_and(|p| exists(p)))
}

unsafe fn load() -> Patch {
    if !exists(c"/ddb-live/patch.so") { return Patch::default(); }
    let module = Library::open(c"/ddb-live/patch.so");
    let symbol = |name: &CStr| module.and_then(|m| m.symbol(name)).map_or(ptr::null_mut(), NonNull::as_ptr);
    let start = symbol(c"ddb_patch_start");
    if start.is_null() || transmute::<Handle, unsafe extern "C" fn(*const Host) -> i32>(start)(&HOST) == 0 {
        diag_text(c"the app's patch does not load".as_ptr());
        return Patch::default();
    }
    diag_text(c"the app's patch is loaded".as_ptr());
    // Each of these is optional; a null pointer becomes None.
    Patch {
        frame: transmute::<Handle, Option<Frame>>(symbol(c"ddb_patch_frame")),
        key: transmute::<Handle, Option<Key>>(symbol(c"ddb_patch_key")),
        submit: transmute::<Handle, Option<Submit>>(symbol(c"ddb_patch_submit")),
        resize: transmute::<Handle, Option<Resize>>(symbol(c"ddb_patch_resize")),
        output: transmute::<Handle, Option<Output>>(symbol(c"ddb_patch_output")),
    }
}
/// Before each frame.
pub(super) unsafe fn frame() {
    let Some(patch) = PATCH.get_or(|| Some(load())) else { return; };
    if let Some(frame) = patch.frame { frame(); }
    if let Some(output) = patch.output { send(output); }
}
/// A piece of what the patch says, and which part of it is left.
struct Speech { piece: [u8; 1 << 14], left: Range<usize> }
/// Pass on what the patch has to say. The app never waits: while nobody takes
/// the last piece, the patch is not asked for another.
unsafe fn send(output: Output) {
    /// `None` if there is no pipe.
    static PIPE: Once<Option<File>> = Once::new();
    static SPEECH: Mutex<Speech> = Mutex::new(Speech { piece: [0; 1 << 14], left: 0..0 });
    let Some(Some(pipe)) = PIPE.get_or(|| Some(File::pipe(c"/ddb-live/output"))) else { return; };
    let Speech { piece, left } = &mut *SPEECH.lock();
    if (*left).is_empty() { *left = 0..output(piece.as_mut_ptr(), piece.len()).min(piece.len()); }
    if (*left).is_empty() { return; }
    left.start += pipe.write(&piece[left.clone()]).unwrap_or(0);
}
/// A key was pressed. Returns true if the app should not see it.
pub(super) unsafe fn key(code: i32, meta: i32, typing: bool) -> bool { PATCH.get().and_then(|p| p.key).is_some_and(|key| key(code, meta, i32::from(typing)) != 0) }
/// The user gave the window another size.
/// Only a patch can make an app draw at another size, so without one the window
/// that the app sees keeps its size and the viewer scales the picture.
pub(super) unsafe fn resize(width: i32, height: i32) {
    let Some(resize) = PATCH.get().and_then(|p| p.resize) else { return; };
    let Some(window) = Library::open(c"/fixture/libandroid.so").and_then(|l| l.symbol(c"ddb_window_resize")) else { return; };
    if transmute::<NonNull<_>, unsafe extern "C" fn(i32, i32) -> i32>(window)(width, height) != 0 { return; }
    resize(width, height);
}
/// Enter was pressed in a text field, and the app has the text. Returns true
/// if the field should stay open for more.
pub(super) unsafe fn submit() -> bool { PATCH.get().and_then(|p| p.submit).is_some_and(|submit| submit() != 0) }
