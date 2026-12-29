//! The clipboard, which the window asks the desktop for. The window decides
//! whether the app may have it; see runtime/graphics/clipboard.hpp.
use super::{diag_text, equals, literal, play::Args, pool, Handle};
use core::{ffi::{c_char, CStr}, ptr};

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
#[repr(C)]
struct Poll { fd: i32, events: i16, revents: i16 }
extern "C" {
    fn open(path: *const c_char, flags: i32, ...) -> i32;
    fn read(fd: i32, to: *mut u8, size: usize) -> isize;
    fn write(fd: i32, from: *const u8, size: usize) -> isize;
    fn ioctl(fd: i32, request: i32, ...) -> i32;
    fn poll(entries: *mut Poll, count: usize, milliseconds: i32) -> i32;
}

pub(super) unsafe fn method(name: *const c_char, sig: *const c_char) -> Option<Handle> {
    METHODS.iter().find(|m| equals(name, m.0) && equals(sig, m.1)).map(|m| ptr::from_ref(m) as Handle)
}
/// Answer a call that returns text.
pub(super) unsafe fn get(method: Handle) -> Option<Handle> {
    if method != ptr::from_ref(&METHODS[0]) as Handle { return None; }
    // Unity expects a string, even if there is nothing.
    Some(text().and_then(|t| pool::intern_utf8(t.as_bytes())).or_else(|| pool::intern_utf8(b"")).unwrap_or(ptr::null_mut()))
}
/// Answer a void call, or report that the method is not one of these.
pub(super) unsafe fn call(method: Handle, args: Handle) -> bool {
    if method != ptr::from_ref(&METHODS[1]) as Handle { return false; }
    let text = Args::List(args).get(0) as Handle;
    if text.is_null() || !literal(text) { return true; }
    if let Some((units, count)) = pool::units(text) {
        copy(core::slice::from_raw_parts(units, count));
        pool::drop_units(units);
    }
    true
}

unsafe fn pipe(known: *mut i32, path: &CStr) -> Option<i32> {
    if *known < 0 { *known = open(path.as_ptr(), 0o2004002); } // O_CLOEXEC|O_NONBLOCK|O_RDWR
    (*known >= 0).then_some(*known)
}
/// The app's calls come from its main thread only.
static mut BUFFER: [u8; HEADER + LONGEST] = [0; HEADER + LONGEST];
static mut SERIAL: u32 = 0;
/// Send a request with what is in the buffer after the header.
unsafe fn send(kind: u32, length: usize) -> Option<()> {
    static mut QUESTIONS: i32 = -1;
    let to = pipe(ptr::addr_of_mut!(QUESTIONS), c"/ddb-live/clipboard")?;
    // Into an empty pipe it goes at once and as a whole.
    let mut left = 0;
    for _ in 0..PATIENCE {
        if ioctl(to, 0x541b, ptr::addr_of_mut!(left)) != 0 { return None; } // FIONREAD
        if left == 0 { break; }
        poll(ptr::null_mut(), 0, 1);
    }
    if left != 0 { return None; }
    SERIAL = SERIAL.wrapping_add(1);
    let all = ptr::addr_of_mut!(BUFFER).cast::<u8>();
    all.cast::<[u32; 2]>().write_unaligned([SERIAL, kind]);
    (write(to, all, HEADER + length) == (HEADER + length) as isize).then_some(())
}

pub(super) unsafe fn copy(units: &[u16]) {
    let to = &mut *ptr::addr_of_mut!(BUFFER);
    let mut length = 0;
    for c in char::decode_utf16(units.iter().copied()) {
        let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
        if length + c.len_utf8() > LONGEST { diag_text(c"The text is too long for the clipboard".as_ptr()); return; }
        length += c.encode_utf8(&mut to[HEADER + length..]).len();
    }
    let _ = send(length as u32, length);
}
/// The desktop's text, valid until the next call here.
pub(super) unsafe fn text() -> Option<&'static str> {
    static mut ANSWERS: i32 = -1;
    let from = pipe(ptr::addr_of_mut!(ANSWERS), c"/ddb-live/clipboard-answer")?;
    let all = ptr::addr_of_mut!(BUFFER).cast::<u8>();
    // An answer that came too late.
    while read(from, all, HEADER + LONGEST) > 0 {}
    send(READ, 0)?;
    let end = super::input::uptime() + i64::from(PATIENCE) * 1_000_000;
    let mut have = 0;
    loop {
        let left = (end - super::input::uptime()) / 1_000_000;
        if left <= 0 { return None; }
        let mut wait = Poll { fd: from, events: 1, revents: 0 };
        poll(&mut wait, 1, left as i32);
        let n = read(from, all.add(have), HEADER + LONGEST - have);
        if n > 0 { have += n as usize; }
        while have >= HEADER {
            let [serial, size] = all.cast::<[u32; 2]>().read_unaligned();
            let size = size as usize;
            if size > LONGEST { return None; }
            if have < HEADER + size { break; }
            if serial == SERIAL { return core::str::from_utf8(core::slice::from_raw_parts(all.add(HEADER), size)).ok(); }
            have -= HEADER + size;
            ptr::copy(all.add(HEADER + size), all, have);
        }
    }
}
