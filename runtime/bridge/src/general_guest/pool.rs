//! Interned strings. A handle points at the string's modified UTF-8 text, so the
//! same storage serves as the string, its characters and its encoded array.
//! Strings live as long as the process: Java code may keep any of them.
use super::{g, Handle};
use core::{ffi::{c_char, CStr}, ptr, sync::atomic::{AtomicBool, Ordering}};

const BYTES: usize = 32 << 20;
const BUCKETS: usize = 1 << 17;
/// Longest string that can be interned.
pub(super) const LONGEST: usize = 1 << 20;
static mut TEXT: [u8; BYTES] = [0; BYTES];
static mut USED: usize = 0;
static mut ENTRIES: usize = 0;
/// Offset + 1 of a string, or 0.
static mut TABLE: [u32; BUCKETS] = [0; BUCKETS];
static LOCK: AtomicBool = AtomicBool::new(false);
struct Unlock;
impl Drop for Unlock { fn drop(&mut self) { LOCK.store(false, Ordering::Release); } }

unsafe extern "C" {
    fn sched_yield() -> i32;
    fn malloc(size: usize) -> Handle;
    fn free(block: Handle);
}

pub(super) unsafe fn intern(p: *const c_char) -> Option<Handle> {
    if p.is_null() { return None; }
    let bytes = CStr::from_ptr(p).to_bytes_with_nul();
    if bytes.len() > LONGEST { return None; }
    let hash = bytes.iter().fold(0x811c9dc5u32, |h, b| (h ^ u32::from(*b)).wrapping_mul(0x01000193));
    while LOCK.swap(true, Ordering::Acquire) { sched_yield(); }
    let _unlock = Unlock;
    let text = ptr::addr_of_mut!(TEXT).cast::<u8>();
    let mut bucket = hash as usize % BUCKETS;
    while TABLE[bucket] != 0 {
        let known = text.add(TABLE[bucket] as usize - 1);
        if CStr::from_ptr(known.cast()).to_bytes_with_nul() == bytes { return Some(known.cast()); }
        bucket = (bucket + 1) % BUCKETS;
    }
    if USED + bytes.len() > BYTES || ENTRIES > BUCKETS / 2 { return None; }
    let added = text.add(USED);
    added.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
    TABLE[bucket] = USED as u32 + 1;
    USED += bytes.len();
    ENTRIES += 1;
    Some(added.cast())
}
/// Handles only ever point at the start of a string.
pub(super) fn contains(h: Handle) -> bool {
    (h as usize).wrapping_sub(ptr::addr_of!(TEXT) as usize) < BYTES
}
/// Like Android and unlike desktop Java, write a surrogate pair as four bytes of
/// ordinary UTF-8. Unity takes a text with the other form for empty.
fn encode(units: &[u16], out: &mut [u8]) -> Option<usize> {
    let (mut from, mut to) = (0, 0);
    while from < units.len() {
        let pair = units.get(from..from + 2).and_then(|p| char::decode_utf16(p.iter().copied()).next()?.ok()).filter(|c| c.len_utf16() == 2);
        to += match pair {
            Some(c) => { let place = out.get_mut(to..to + 4)?; from += 2; c.encode_utf8(place).len() }
            None => { from += 1; g::encode_mutf8(&units[from - 1..from], &mut out[to..])? }
        };
    }
    Some(to)
}
/// The opposite, which takes both forms.
fn decode(mut bytes: &[u8], out: &mut [u16]) -> Option<usize> {
    let mut count = 0;
    while !bytes.is_empty() {
        let plain = bytes.iter().position(|b| *b >= 0xf0).unwrap_or(bytes.len());
        count += g::decode_mutf8(&bytes[..plain], &mut out[count..])?;
        bytes = &bytes[plain..];
        if bytes.is_empty() { break; }
        let c = core::str::from_utf8(bytes.get(..4)?).ok()?.chars().next()?;
        count += c.encode_utf16(out.get_mut(count..count + 2)?).len();
        bytes = &bytes[4..];
    }
    Some(count)
}
/// Decode an interned string to UTF-16 on the heap. `drop_units` frees it.
pub(super) unsafe fn units(h: Handle) -> Option<(*mut u16, usize)> {
    let bytes = CStr::from_ptr(h.cast()).to_bytes();
    let out = malloc(2 * (bytes.len() + 1)).cast::<u16>();
    if out.is_null() { return None; }
    out.write_bytes(0, bytes.len() + 1);
    match decode(bytes, core::slice::from_raw_parts_mut(out, bytes.len() + 1)) {
        Some(count) => Some((out, count)),
        None => { free(out.cast()); None }
    }
}
pub(super) unsafe fn drop_units(units: *const u16) { free(units.cast_mut().cast()); }
/// Intern UTF-16 text.
pub(super) unsafe fn intern_units(units: &[u16]) -> Option<Handle> {
    let size = 3 * units.len() + 1;
    let out = malloc(size).cast::<u8>();
    if out.is_null() { return None; }
    out.write_bytes(0, size);
    let known = encode(units, core::slice::from_raw_parts_mut(out, size - 1))
        .and_then(|_| intern(out.cast()));
    free(out.cast());
    known
}
/// Intern ordinary UTF-8 text.
pub(super) unsafe fn intern_utf8(bytes: &[u8]) -> Option<Handle> {
    let text = core::str::from_utf8(bytes).ok()?;
    let units = malloc(2 * (bytes.len() + 1)).cast::<u16>();
    if units.is_null() { return None; }
    let mut count = 0;
    for unit in text.encode_utf16() { units.add(count).write(unit); count += 1; }
    let known = intern_units(core::slice::from_raw_parts(units, count));
    free(units.cast());
    known
}
