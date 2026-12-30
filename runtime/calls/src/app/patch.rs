//! A patch for one app, which its launcher gives along. DroidBridge itself changes no app.
//! docs/patches.md describes this. Java's side (`ddb.runtime.Patch`) calls its other functions.
use super::complain;
use core::{ffi::{c_char, c_void, CStr}, fmt::Write, mem::transmute, ptr::{self, NonNull}};
use ddb_system::{exists, text, Library, Text};

/// Where the launcher puts it.
pub const PATH: &CStr = c"/ddb-live/patch.so";
const VERSION: usize = 1;
const LONGEST_LINE: usize = 1 << 12;

/// What a patch can use.
#[repr(C)]
struct Host {
    version: usize,
    /// A symbol of one of the app's libraries, or null.
    find: unsafe extern "C" fn(library: *const c_char, name: *const c_char) -> *mut c_void,
    log: unsafe extern "C" fn(text: *const c_char),
    /// Whether the launcher was given `--option NAME`.
    option: unsafe extern "C" fn(name: *const c_char) -> i32,
}
static HOST: Host = Host { version: VERSION, find, log, option };

/// `before` and a name of the patch as a path.
unsafe fn path(before: &str, name: *const c_char) -> Option<Text<256>> {
    let mut path = Text::<256>::new();
    // SAFETY: The caller promises that it is null or ends with a zero.
    let (name, _) = unsafe { text(name, 200) }?;
    if name.is_empty() || name.contains(&b'/') { return None; }
    before.bytes().chain(name.iter().copied()).chain([0]).all(|byte| path.push(byte)).then_some(path)
}
unsafe extern "C" fn find(library: *const c_char, name: *const c_char) -> *mut c_void {
    if name.is_null() { return ptr::null_mut(); }
    // SAFETY: A patch gives texts with a zero at the end. The library belongs to the app.
    unsafe {
        let found = path("/fixture/", library).and_then(|path| Library::open(CStr::from_bytes_with_nul(path.bytes()).ok()?)?.symbol(CStr::from_ptr(name)));
        found.map_or(ptr::null_mut(), NonNull::as_ptr)
    }
}
unsafe extern "C" fn log(line: *const c_char) {
    // SAFETY: As above.
    let Some((line, _)) = (unsafe { text(line, LONGEST_LINE) }) else { return; };
    complain(format_args!("{}", Shown(line)));
}
struct Shown<'a>(&'a [u8]);
impl core::fmt::Display for Shown<'_> {
    fn fmt(&self, to: &mut core::fmt::Formatter) -> core::fmt::Result { self.0.iter().try_for_each(|&byte| to.write_char(if byte.is_ascii_graphic() || byte == b' ' { byte.into() } else { '?' })) }
}
unsafe extern "C" fn option(name: *const c_char) -> i32 {
    // SAFETY: As above.
    let path = unsafe { path("/ddb-live/option-", name) };
    path.is_some_and(|path| CStr::from_bytes_with_nul(path.bytes()).is_ok_and(exists)).into()
}

/// Returns whether the patch is one and wants to be used.
pub fn start(library: Library) -> bool {
    library.symbol(c"ddb_patch_start").is_some_and(|start| {
        // SAFETY: docs/patches.md says that a function with this name is one like this.
        let start = unsafe { transmute::<NonNull<c_void>, unsafe extern "C" fn(*const Host) -> i32>(start) };
        // SAFETY: As above.
        unsafe { start(&HOST) != 0 }
    })
}
