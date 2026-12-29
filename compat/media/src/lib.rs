//! Android's `libmediandk.so`: only `AMediaFormat`, a list of named numbers. There is
//! nothing here to decode sound or video with.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{ffi::c_char, ptr, slice};
use ddb_system::{abort, free, text, Block, Plain};

const ENTRIES: usize = 32;
/// One without a name is not used yet.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Entry { name: [u8; 96], value: i64, size: usize }
// SAFETY: It only has numbers.
unsafe impl Plain for Entry {}
/// Points to the first of the entries. Only the app decides how long it exists.
pub type Format = *mut Entry;

#[no_mangle]
pub extern "C" fn AMediaFormat_new() -> Format { Block::new(ENTRIES).map_or(ptr::null_mut(), Block::leak) }
/// # Safety
/// The format is null or exists, and is not used after this.
#[no_mangle]
pub unsafe extern "C" fn AMediaFormat_delete(format: Format) -> i32 {
    // SAFETY: The caller promises this.
    unsafe { free(format); }
    0
}

/// The entry with this name, or the one that can become it.
///
/// # Safety
/// The format is null or exists, and nobody else uses it. The name is null or ends with a zero.
unsafe fn find<'a>(format: Format, name: *const c_char) -> Option<(&'a mut Entry, &'a [u8])> {
    // SAFETY: The caller promises this.
    let (name, true) = (unsafe { text(name, 95) })? else { return None; };
    if format.is_null() || name.is_empty() { return None; }
    // SAFETY: A format has that many entries, and the caller promises the rest.
    let entries = unsafe { slice::from_raw_parts_mut(format, ENTRIES) };
    entries.iter_mut().find(|entry| entry.size == 0 || (entry.name.starts_with(name) && entry.name[name.len()] == 0)).map(|entry| (entry, name))
}
/// # Safety
/// As for `find`.
unsafe fn set(format: Format, name: *const c_char, value: i64, size: usize) {
    // The app would not learn that there is no room, and use an old value.
    // SAFETY: The caller promises this.
    let Some((entry, name)) = (unsafe { find(format, name) }) else { abort() };
    entry.name[..name.len()].copy_from_slice(name);
    (entry.value, entry.size) = (value, size);
}
/// # Safety
/// As for `find`, and `out` is null or a place for the number.
unsafe fn get<T>(format: Format, name: *const c_char, out: *mut T, from: fn(i64) -> T) -> bool {
    // SAFETY: The caller promises this.
    let Some((entry, _)) = (unsafe { find(format, name) }) else { return false; };
    if out.is_null() || entry.size != size_of::<T>() { return false; }
    // SAFETY: As above.
    unsafe { out.write(from(entry.value)); }
    true
}

/// # Safety
/// The format exists, and no other thread uses it. The name ends with a zero.
#[no_mangle]
pub unsafe extern "C" fn AMediaFormat_setInt32(format: Format, name: *const c_char, value: i32) {
    // SAFETY: The caller promises this.
    unsafe { set(format, name, value.into(), 4) }
}
/// # Safety
/// As for `AMediaFormat_setInt32`.
#[no_mangle]
pub unsafe extern "C" fn AMediaFormat_setInt64(format: Format, name: *const c_char, value: i64) {
    // SAFETY: The caller promises this.
    unsafe { set(format, name, value, 8) }
}
/// # Safety
/// As for `AMediaFormat_setInt32`, and `out` is null or a place for the number.
#[no_mangle]
pub unsafe extern "C" fn AMediaFormat_getInt32(format: Format, name: *const c_char, out: *mut i32) -> bool {
    // SAFETY: The caller promises this.
    unsafe { get(format, name, out, |value| value as i32) }
}
/// # Safety
/// As for `AMediaFormat_getInt32`.
#[no_mangle]
pub unsafe extern "C" fn AMediaFormat_getInt64(format: Format, name: *const c_char, out: *mut i64) -> bool {
    // SAFETY: The caller promises this.
    unsafe { get(format, name, out, |value| value) }
}
