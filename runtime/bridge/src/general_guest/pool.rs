//! Interned strings. A handle points at the string's modified UTF-8 text, so the
//! same storage serves as the string, its characters and its encoded array.
//! Strings live as long as the process: Java code may keep any of them.
use super::{g, Handle};
use core::{cell::UnsafeCell, ffi::{c_char, CStr}, ptr};
use ddb_system::{free, Block, Mutex};

const BYTES: usize = 32 << 20;
const BUCKETS: usize = 1 << 17;
/// Longest string that can be interned.
pub(super) const LONGEST: usize = 1 << 20;
/// Where the strings are. Each part is written once, before its address is known.
struct Text(UnsafeCell<[u8; BYTES]>);
// SAFETY: New strings are only added under the lock of `INDEX`, behind all that others can read.
unsafe impl Sync for Text {}
static TEXT: Text = Text(UnsafeCell::new([0; BYTES]));
struct Index { used: usize, entries: usize, /** Offset + 1 of a string, or 0. */ table: [u32; BUCKETS] }
static INDEX: Mutex<Index> = Mutex::new(Index { used: 0, entries: 0, table: [0; BUCKETS] });

pub(super) unsafe fn intern(p: *const c_char) -> Option<Handle> {
    if p.is_null() { None } else { intern_bytes(CStr::from_ptr(p).to_bytes()) }
}
/// Text without a zero. If there is one, the string ends there.
pub(super) fn intern_bytes(bytes: &[u8]) -> Option<Handle> {
    let bytes = bytes.split(|b| *b == 0).next().unwrap_or(bytes);
    let size = bytes.len() + 1;
    if size > LONGEST { return None; }
    let hash = bytes.iter().chain(&[0]).fold(0x811c9dc5u32, |h, b| (h ^ u32::from(*b)).wrapping_mul(0x01000193));
    let mut index = INDEX.lock();
    let text = TEXT.0.get().cast::<u8>();
    let mut bucket = hash as usize % BUCKETS;
    while index.table[bucket] != 0 {
        // SAFETY: The table only has offsets of strings in the text.
        let known = unsafe { text.add(index.table[bucket] as usize - 1) };
        // SAFETY: Every string there ends with a zero and never changes.
        if unsafe { CStr::from_ptr(known.cast()) }.to_bytes() == bytes { return Some(known.cast()); }
        bucket = (bucket + 1) % BUCKETS;
    }
    if index.used + size > BYTES || index.entries > BUCKETS / 2 { return None; }
    // SAFETY: There is room for the string, and nobody knows that place yet. The zero after it is there.
    let added = unsafe {
        let added = text.add(index.used);
        added.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
        added
    };
    index.table[bucket] = index.used as u32 + 1;
    index.used += size;
    index.entries += 1;
    Some(added.cast())
}
/// Handles only ever point at the start of a string.
pub(super) fn contains(h: Handle) -> bool {
    (h as usize).wrapping_sub(TEXT.0.get() as usize) < BYTES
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
/// Decode an interned string to UTF-16. The count may be less than the block has.
pub(super) unsafe fn units(h: Handle) -> Option<(Block<u16>, usize)> {
    let bytes = CStr::from_ptr(h.cast()).to_bytes();
    let mut out = Block::new(bytes.len() + 1)?;
    let count = decode(bytes, &mut out)?;
    Some((out, count))
}
/// The same for the app, until `drop_units`.
pub(super) unsafe fn lend_units(h: Handle) -> *const u16 { units(h).map_or(ptr::null(), |(units, _)| units.leak()) }
pub(super) unsafe fn drop_units(units: *const u16) { free(units.cast_mut()); }
/// Intern UTF-16 text.
pub(super) fn intern_units(units: &[u16]) -> Option<Handle> {
    let mut out = Block::<u8>::new(3 * units.len())?;
    let size = encode(units, &mut out)?;
    intern_bytes(&out[..size])
}
/// Intern ordinary UTF-8 text.
pub(super) fn intern_utf8(bytes: &[u8]) -> Option<Handle> {
    let text = core::str::from_utf8(bytes).ok()?;
    let mut units = Block::<u16>::new(bytes.len() + 1)?;
    let mut count = 0;
    for (to, unit) in units.iter_mut().zip(text.encode_utf16()) { *to = unit; count += 1; }
    intern_units(&units[..count])
}
