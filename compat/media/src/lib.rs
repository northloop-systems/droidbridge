//! Android's `libmediandk.so`: `AMediaFormat`, a list of named values. There is nothing
//! here to decode sound or video with, so `codec.rs` answers as a phone that cannot.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{ffi::{c_char, c_void}, ptr, slice};
use ddb_system::{abort, free, text, Block, Plain};

mod codec;
mod keys;
pub use {codec::*, keys::*};

const ENTRIES: usize = 32;
const LONGEST_TEXT: usize = 64 * 1024;
/// What a value is. These are numbers so that an entry of zeros is valid.
const NOTHING: u32 = 0;
const INT32: u32 = 1;
const INT64: u32 = 2;
const FLOAT: u32 = 3;
const TEXT: u32 = 4;
const BUFFER: u32 = 5;
/// One of the kind `NOTHING` is not used yet.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Entry { name: [u8; 96], value: i64, size: usize, kind: u32 }
// SAFETY: It only has numbers.
unsafe impl Plain for Entry {}
impl Entry {
    /// End the text or the buffer that belongs to it, if there is one.
    fn clear(&mut self) {
        // SAFETY: These values come from `Block::leak`, and nothing keeps them after this.
        if matches!(self.kind, TEXT | BUFFER) { unsafe { free(self.value as *mut u8); } }
        self.kind = NOTHING;
    }
}
/// Points to the first of the entries. Only the app decides how long it exists.
pub type Format = *mut Entry;

#[no_mangle]
pub extern "C" fn AMediaFormat_new() -> Format { Block::new(ENTRIES).map_or(ptr::null_mut(), Block::leak) }
/// # Safety
/// The format is null or exists, and is not used after this.
#[no_mangle]
pub unsafe extern "C" fn AMediaFormat_delete(format: Format) -> i32 {
    if format.is_null() { return 0; }
    // SAFETY: A format has that many entries, and the caller promises the rest.
    unsafe { slice::from_raw_parts_mut(format, ENTRIES) }.iter_mut().for_each(Entry::clear);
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
    entries.iter_mut().find(|entry| entry.kind == NOTHING || (entry.name.starts_with(name) && entry.name[name.len()] == 0)).map(|entry| (entry, name))
}
/// # Safety
/// As for `find`.
unsafe fn set(format: Format, name: *const c_char, kind: u32, value: i64, size: usize) {
    // The app would not learn that there is no room, and use an old value.
    // SAFETY: The caller promises this.
    let Some((entry, name)) = (unsafe { find(format, name) }) else { abort() };
    entry.clear();
    entry.name[..name.len()].copy_from_slice(name);
    (entry.kind, entry.value, entry.size) = (kind, value, size);
}
/// Keep a copy of these bytes, with a zero after them.
///
/// # Safety
/// As for `find`.
unsafe fn set_bytes(format: Format, name: *const c_char, kind: u32, bytes: &[u8]) {
    let Some(mut copy) = Block::<u8>::new(bytes.len() + 1) else { abort() };
    copy[..bytes.len()].copy_from_slice(bytes);
    // SAFETY: The caller promises this.
    unsafe { set(format, name, kind, copy.leak() as i64, bytes.len()) }
}
/// # Safety
/// As for `find`, and `out` is null or a place for the value.
unsafe fn get<T>(format: Format, name: *const c_char, kind: u32, out: *mut T, from: fn(i64) -> T) -> bool {
    // SAFETY: The caller promises this.
    let Some((entry, _)) = (unsafe { find(format, name) }) else { return false; };
    if out.is_null() || entry.kind != kind { return false; }
    // SAFETY: As above.
    unsafe { out.write(from(entry.value)); }
    true
}

macro_rules! numbers {
    ($($set:ident $get:ident $type:ty, $kind:ident, $to:expr, $from:expr;)*) => { $(
        /// # Safety
        /// The format exists, and no other thread uses it. The name ends with a zero.
        #[no_mangle]
        pub unsafe extern "C" fn $set(format: Format, name: *const c_char, value: $type) {
            // SAFETY: The caller promises this.
            unsafe { set(format, name, $kind, $to(value), 0) }
        }
        /// # Safety
        /// The same, and `out` is null or a place for the number.
        #[no_mangle]
        pub unsafe extern "C" fn $get(format: Format, name: *const c_char, out: *mut $type) -> bool {
            // SAFETY: The caller promises this.
            unsafe { get(format, name, $kind, out, $from) }
        }
    )* };
}
numbers! {
    AMediaFormat_setInt32 AMediaFormat_getInt32 i32, INT32, i64::from, |value| value as i32;
    AMediaFormat_setInt64 AMediaFormat_getInt64 i64, INT64, core::convert::identity, |value| value;
    AMediaFormat_setFloat AMediaFormat_getFloat f32, FLOAT, |value: f32| i64::from(value.to_bits()), |value| f32::from_bits(value as u32);
}
/// # Safety
/// As for `AMediaFormat_setInt32`, and the value ends with a zero.
#[no_mangle]
pub unsafe extern "C" fn AMediaFormat_setString(format: Format, name: *const c_char, value: *const c_char) {
    // SAFETY: The caller promises this.
    let Some((value, true)) = (unsafe { text(value, LONGEST_TEXT) }) else { abort() };
    // SAFETY: As above.
    unsafe { set_bytes(format, name, TEXT, value) }
}
/// The text belongs to the format, until it gets another value.
///
/// # Safety
/// As for `AMediaFormat_getInt32`.
#[no_mangle]
pub unsafe extern "C" fn AMediaFormat_getString(format: Format, name: *const c_char, out: *mut *const c_char) -> bool {
    // SAFETY: The caller promises this.
    unsafe { get(format, name, TEXT, out, |value| value as *const c_char) }
}
/// # Safety
/// As for `AMediaFormat_setInt32`, and `data` has that many bytes.
#[no_mangle]
pub unsafe extern "C" fn AMediaFormat_setBuffer(format: Format, name: *const c_char, data: *const c_void, size: usize) {
    if data.is_null() && size > 0 { abort() }
    // SAFETY: The caller promises this.
    let data = if size == 0 { &[] } else { unsafe { slice::from_raw_parts(data.cast(), size) } };
    // SAFETY: As above.
    unsafe { set_bytes(format, name, BUFFER, data) }
}
/// # Safety
/// As for `AMediaFormat_getString`, and `size` is a place for a number.
#[no_mangle]
pub unsafe extern "C" fn AMediaFormat_getBuffer(format: Format, name: *const c_char, data: *mut *mut c_void, size: *mut usize) -> bool {
    // SAFETY: The caller promises this.
    let Some((entry, _)) = (unsafe { find(format, name) }) else { return false; };
    if size.is_null() { return false; }
    // SAFETY: As above.
    if !unsafe { get(format, name, BUFFER, data, |value| value as *mut c_void) } { return false; }
    // SAFETY: As above.
    unsafe { size.write(entry.size); }
    true
}
