//! Bounded local Media NDK format metadata. No decoder or device services.
#![no_std]
use core::{ffi::c_char, mem::size_of, ptr};

#[repr(C)]
struct Entry {
    key: [u8; 96],
    value: i64,
    width: u8,
}

#[repr(C)]
pub struct Format {
    entries: [Entry; 32],
}

extern "C" {
    fn calloc(count: usize, bytes: usize) -> *mut Format;
    fn free(format: *mut Format);
}

#[no_mangle]
pub unsafe extern "C" fn AMediaFormat_new() -> *mut Format {
    calloc(1, size_of::<Format>())
}

#[no_mangle]
pub unsafe extern "C" fn AMediaFormat_delete(format: *mut Format) -> i32 {
    free(format);
    0
}

// As with the NDK, the caller owns the format and serializes access.
unsafe fn lookup(format: *mut Format, name: *const c_char, create: bool) -> *mut Entry {
    if format.is_null() || name.is_null() { return ptr::null_mut(); }
    let mut key = [0u8; 96];
    for (index, byte) in key.iter_mut().enumerate() {
        *byte = *name.add(index) as u8;
        if *byte == 0 { break; }
    }
    if key[0] == 0 || key[95] != 0 { return ptr::null_mut(); }
    for entry in &mut (*format).entries {
        if entry.width == 0 && create { entry.key = key; }
        if entry.key == key { return entry; }
    }
    ptr::null_mut()
}

macro_rules! integer {
    ($set:ident, $get:ident, $ty:ty) => {
        #[no_mangle]
        pub unsafe extern "C" fn $set(format: *mut Format, name: *const c_char, value: $ty) {
            let entry = lookup(format, name, true);
            // A void setter cannot report overflow. Do not leave stale metadata.
            if entry.is_null() { abort(); }
            (*entry).value = value as i64;
            (*entry).width = size_of::<$ty>() as u8;
        }
        #[no_mangle]
        pub unsafe extern "C" fn $get(format: *mut Format, name: *const c_char, out: *mut $ty) -> bool {
            let entry = lookup(format, name, false);
            if entry.is_null() || out.is_null() || (*entry).width != size_of::<$ty>() as u8 {
                return false;
            }
            *out = (*entry).value as $ty;
            true
        }
    };
}

extern "C" { fn abort() -> !; }
integer!(AMediaFormat_setInt32, AMediaFormat_getInt32, i32);
integer!(AMediaFormat_setInt64, AMediaFormat_getInt64, i64);
