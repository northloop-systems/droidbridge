//! The clipboard, which the window asks the desktop for. The window decides
//! whether the app may have it; see runtime/graphics/clipboard.hpp.
use super::{super::complain, equals, literal, play::Args, pool, Handle};
use core::{ffi::c_char, ptr};
use ddb_system::{sleep, uptime, File, Mutex, Once};

/// Bytes of UTF-8. With the header it fits into an empty pipe.
const LONGEST: usize = 1 << 15;
const HEADER: usize = 8;
const READ: u32 = u32::MAX;
/// Milliseconds to wait for the window.
const PATIENCE: i32 = 500;

/// Methods libunity calls on UnityPlayer.
static METHODS: [(&[u8], &[u8]); 2] = [
    (b"getClipboardText\0", b"()Ljava/lang/String;\0"),
    (b"setClipboardText\0", b"(Ljava/lang/String;)V\0"),
];
pub(super) unsafe fn method(name: *const c_char, sig: *const c_char) -> Option<Handle> {
    METHODS.iter().find(|m| equals(name, m.0) && equals(sig, m.1)).map(|m| ptr::from_ref(m) as Handle)
}
/// Answer a call that returns text.
pub(super) fn get(method: Handle) -> Option<Handle> {
    if method != ptr::from_ref(&METHODS[0]) as Handle { return None; }
    // Unity expects a string, even if there is nothing.
    Some(text(|t| pool::intern_utf8(t.as_bytes())).flatten().or_else(|| pool::intern_bytes(b"")).unwrap_or(ptr::null_mut()))
}
/// Answer a void call, or report that the method is not one of these.
pub(super) unsafe fn call(method: Handle, args: Handle) -> bool {
    if method != ptr::from_ref(&METHODS[1]) as Handle { return false; }
    let text = Args::List(args).get(0) as Handle;
    if text.is_null() || !literal(text) { return true; }
    if let Some((units, count)) = pool::units(text) {
        copy(&units[..count]);
    }
    true
}

static QUESTIONS: Once<File> = Once::new();
static ANSWERS: Once<File> = Once::new();
/// The number of the last request, and room for one message.
struct Desk { serial: u32, message: [u8; HEADER + LONGEST] }
static DESK: Mutex<Desk> = Mutex::new(Desk { serial: 0, message: [0; HEADER + LONGEST] });
fn word(from: &[u8]) -> u32 { u32::from_le_bytes([from[0], from[1], from[2], from[3]]) }
/// Send a request with what is in the message after the header.
fn send(desk: &mut Desk, kind: u32, length: usize) -> Option<()> {
    let to = QUESTIONS.get_or(|| File::pipe(c"/ddb-live/clipboard"))?;
    // Into an empty pipe it goes at once and as a whole.
    let mut patience = PATIENCE;
    while to.waiting()? != 0 {
        if patience == 0 { return None; }
        patience -= 1;
        sleep(1_000_000);
    }
    desk.serial = desk.serial.wrapping_add(1);
    desk.message[..4].copy_from_slice(&desk.serial.to_le_bytes());
    desk.message[4..HEADER].copy_from_slice(&kind.to_le_bytes());
    (to.write(&desk.message[..HEADER + length]) == Some(HEADER + length)).then_some(())
}

pub(super) fn copy(units: &[u16]) {
    let desk = &mut *DESK.lock();
    let mut length = 0;
    for c in char::decode_utf16(units.iter().copied()) {
        let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
        if length + c.len_utf8() > LONGEST { complain(b"The text is too long for the clipboard\n"); return; }
        length += c.encode_utf8(&mut desk.message[HEADER + length..]).len();
    }
    let _ = send(desk, length as u32, length);
}
/// Look at the desktop's text, if there is any.
pub(super) fn text<T>(look: impl FnOnce(&str) -> T) -> Option<T> {
    let from = ANSWERS.get_or(|| File::pipe(c"/ddb-live/clipboard-answer"))?;
    let desk = &mut *DESK.lock();
    // An answer that came too late.
    while from.read(&mut desk.message).is_some_and(|n| n > 0) {}
    send(desk, READ, 0)?;
    let (serial, message) = (desk.serial, &mut desk.message);
    let end = uptime() + i64::from(PATIENCE) * 1_000_000;
    let mut have = 0;
    loop {
        let left = (end - uptime()) / 1_000_000;
        if left <= 0 { return None; }
        from.wait(left as i32);
        have += from.read(&mut message[have..]).unwrap_or(0);
        while have >= HEADER {
            let (answers, size) = (word(message), word(&message[4..]) as usize);
            if size > LONGEST { return None; }
            if have < HEADER + size { break; }
            if answers == serial { return core::str::from_utf8(&message[HEADER..HEADER + size]).ok().map(look); }
            message.copy_within(HEADER + size..have, 0);
            have -= HEADER + size;
        }
    }
}
