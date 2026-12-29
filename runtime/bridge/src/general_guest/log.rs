//! What the app asks for goes to the log. A session can last for hours, so the
//! same text stops after a while.
use super::{super::complain, live};
use core::{ffi::{c_char, CStr}, sync::atomic::{AtomicU32, Ordering}};

const LONGEST: usize = 240;
const OFTEN: u32 = 100;

pub(super) fn note_bytes(text: &[u8]) {
    let text = &text[..text.len().min(LONGEST)];
    let hash = text.iter().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(*b)).wrapping_mul(0x0100_0193));
    if live() {
        static SEEN: [AtomicU32; 1024] = [const { AtomicU32::new(0) }; 1024];
        if SEEN[(hash ^ hash >> 16) as usize % SEEN.len()].fetch_add(1, Ordering::Relaxed) >= OFTEN { return; }
    }
    // Text that is cut may end within a character.
    complain(match core::str::from_utf8(text) { Ok(text) => text, Err(e) => core::str::from_utf8(&text[..e.valid_up_to()]).unwrap_or("?") });
}
pub(super) fn note(text: &str) { note_bytes(text.as_bytes()); }
/// The same for text of the app, or null.
pub(super) unsafe fn note_text(text: *const c_char) { if !text.is_null() { note_bytes(CStr::from_ptr(text).to_bytes()); } }
