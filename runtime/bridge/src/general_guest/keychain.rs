//! The key-value store behind EOSSDK's Keychain_ReadValue and
//! Keychain_WriteValue. Android keeps it in the app's private preferences; here
//! it is a file in the app's data directory, so an account survives a restart.
use super::{intern_ascii, literal, Handle};
use core::{ffi::CStr, ptr};

const PATH: &[u8] = b"/tmp/.ddb-keychain\0";
const MAX: usize = 32;
static mut ENTRIES: [[Handle; 2]; MAX] = [[ptr::null_mut(); 2]; MAX];
static mut COUNT: usize = 0;
static mut LOADED: bool = false;
static mut FILE: [u8; 1 << 18] = [0; 1 << 18];

unsafe extern "C" {
    fn open(path: *const u8, flags: i32, ...) -> i32;
    fn read(fd: i32, out: *mut u8, size: usize) -> isize;
    fn close(fd: i32) -> i32;
}

unsafe fn put(key: Handle, value: Handle) -> bool {
    let i = (0..COUNT).find(|&i| ENTRIES[i][0] == key).unwrap_or(COUNT);
    if i == MAX { return false; }
    ENTRIES[i] = [key, value];
    COUNT = COUNT.max(i + 1);
    true
}
/// The file holds NUL-terminated keys and values in turn.
unsafe fn load() {
    if LOADED { return; }
    LOADED = true;
    let fd = open(PATH.as_ptr(), 0, 0);
    if fd < 0 { return; }
    let file = ptr::addr_of_mut!(FILE).cast::<u8>();
    let mut size = 0;
    while size < (1 << 18) - 1 {
        let n = read(fd, file.add(size), (1 << 18) - 1 - size);
        if n <= 0 { break; }
        size += n as usize;
    }
    close(fd);
    file.add(size).write(0);
    let mut key = None;
    let mut from = 0;
    while from < size {
        let text = CStr::from_ptr(file.add(from).cast());
        from += text.to_bytes().len() + 1;
        let Some(h) = intern_ascii(text.as_ptr()) else { return; };
        match key.take() { None => key = Some(h), Some(k) => { put(k, h); } }
    }
}
/// The SDK reads an absent key as an empty string.
pub(super) unsafe fn get(key: Handle) -> Handle {
    load();
    (0..COUNT).find(|&i| ENTRIES[i][0] == key).map(|i| ENTRIES[i][1])
        .or_else(|| intern_ascii(b"\0".as_ptr().cast())).unwrap_or(ptr::null_mut())
}
pub(super) unsafe fn set(key: Handle, value: Handle) -> bool {
    load();
    if !literal(key) || !literal(value) || !put(key, value) { return false; }
    // O_WRONLY | O_CREAT | O_TRUNC, readable only by the app.
    let fd = open(PATH.as_ptr(), 0o1101, 0o600);
    if fd < 0 { return false; }
    let mut saved = true;
    for i in 0..COUNT {
        for h in ENTRIES[i] {
            let bytes = CStr::from_ptr(h.cast()).to_bytes_with_nul();
            saved &= super::super::write(fd, bytes.as_ptr().cast(), bytes.len()) == bytes.len() as isize;
        }
    }
    close(fd);
    saved
}
