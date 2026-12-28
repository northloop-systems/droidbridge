//! What this app is. The launcher lists it in /fixture/app: the package name on
//! the first line, then the file name of each split APK.
use super::{intern_ascii, Handle};
use core::{ffi::{c_char, CStr}, ptr};

const SPLITS: usize = 8;
static mut TEXT: [u8; 2048] = [0; 2048];
static mut PACKAGE: Handle = ptr::null_mut();
static mut SPLIT: [Handle; SPLITS] = [ptr::null_mut(); SPLITS];
static mut COUNT: usize = 0;

/// Returns false if there is no such list, as in the smaller fixtures.
pub(super) unsafe fn load() -> bool {
    extern "C" {
        fn open(path: *const c_char, flags: i32, ...) -> i32;
        fn read(fd: i32, out: *mut u8, size: usize) -> isize;
        fn close(fd: i32) -> i32;
    }
    let fd = open(c"/fixture/app".as_ptr(), 0);
    if fd < 0 { return false; }
    let text = &mut *ptr::addr_of_mut!(TEXT);
    let size = read(fd, text.as_mut_ptr(), text.len());
    close(fd);
    let Some(text) = usize::try_from(size).ok().and_then(|n| text.get(..n)) else { return false; };
    let mut path = [0; 256];
    for (i, line) in text.split(|b| *b == b'\n').take_while(|l| !l.is_empty()).enumerate() {
        let folder: &[u8] = if i == 0 { b"" } else { b"/fixture/" };
        let end = folder.len() + line.len();
        if end >= path.len() || i > SPLITS { return false; }
        path[..folder.len()].copy_from_slice(folder);
        path[folder.len()..end].copy_from_slice(line);
        path[end] = 0;
        let Some(name) = intern_ascii(path.as_ptr().cast()) else { return false; };
        if i == 0 { PACKAGE = name; } else { SPLIT[i - 1] = name; COUNT = i; }
    }
    !PACKAGE.is_null()
}
pub(super) unsafe fn package() -> Handle { PACKAGE }
/// The paths of the split APKs.
pub(super) unsafe fn splits() -> &'static [Handle] { &(&*ptr::addr_of!(SPLIT))[..COUNT] }
/// Whether a string starts with the package name, as the names of its settings do.
pub(super) unsafe fn named(text: *const c_char) -> bool {
    !PACKAGE.is_null() && !text.is_null() && CStr::from_ptr(text).to_bytes().starts_with(CStr::from_ptr(PACKAGE.cast()).to_bytes())
}
