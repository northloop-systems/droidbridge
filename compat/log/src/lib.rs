//! Android's `liblog.so`: messages of the app become lines in the runtime's own log.
//! `format.c` has the functions that put values into a message.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{ffi::{c_char, c_int}, fmt::Write, sync::atomic::{AtomicI32, Ordering}};
use ddb_system::{text, Mutex, Text, ERRORS};

const DEFAULT: c_int = 1;
const VERBOSE: c_int = 2;
const FATAL: c_int = 7;
const SILENT: c_int = 8;
/// The only log that apps should use.
const MAIN: c_int = 0;
const LONGEST_TAG: usize = 128;
const LONGEST_MESSAGE: usize = 1024;

static MINIMUM: AtomicI32 = AtomicI32::new(DEFAULT);
/// How much an app may still write. One that never stops must not fill the disk.
static LEFT: Mutex<usize> = Mutex::new(128 * 1024);

#[no_mangle]
pub extern "C" fn __android_log_is_loggable(priority: c_int, _tag: *const c_char, default: c_int) -> c_int {
    let minimum = match MINIMUM.load(Ordering::Relaxed) { DEFAULT => default, minimum => minimum };
    c_int::from((VERBOSE..=FATAL).contains(&priority) && (VERBOSE..=SILENT).contains(&minimum) && priority >= minimum)
}
#[no_mangle]
pub extern "C" fn __android_log_get_minimum_priority() -> c_int { MINIMUM.load(Ordering::Relaxed) }
/// Returns the one before.
#[no_mangle]
pub extern "C" fn __android_log_set_minimum_priority(priority: c_int) -> c_int {
    if (DEFAULT..=SILENT).contains(&priority) { MINIMUM.swap(priority, Ordering::Relaxed) } else { MINIMUM.load(Ordering::Relaxed) }
}

/// Add as much of an app's text as is allowed. It can neither start a new line, which
/// could look like one of the runtime, nor control the terminal.
fn add<const N: usize>(line: &mut Text<N>, text: &[u8]) {
    for &byte in text { line.push(if (b' '..=b'~').contains(&byte) { byte } else { b'?' }); }
}
/// Returns 1 if the message was written, -1 if not.
///
/// # Safety
/// Each text is null or ends with a zero.
#[no_mangle]
pub unsafe extern "C" fn __android_log_buf_write(log: c_int, priority: c_int, tag: *const c_char, message: *const c_char) -> c_int {
    // SAFETY: The caller promises this.
    let tag = unsafe { text(tag, LONGEST_TAG) }.map_or(&b"null"[..], |(tag, _)| tag);
    // SAFETY: As above.
    let Some((message, _)) = (unsafe { text(message, LONGEST_MESSAGE) }) else { return -1; };
    if log != MAIN || __android_log_is_loggable(priority, core::ptr::null(), VERBOSE) == 0 { return -1; }
    let mut line = Text::<{ LONGEST_TAG + LONGEST_MESSAGE + 32 }>::new();
    // There is room for all of this.
    let _ = write!(line, "[DDB android log {priority}] ");
    add(&mut line, tag);
    let _ = line.write_str(": ");
    add(&mut line, message);
    line.push(b'\n');
    let line = line.bytes();
    // Nobody else writes in the middle of it.
    let mut left = LEFT.lock();
    let Some(rest) = left.checked_sub(line.len()) else { return -1; };
    *left = rest;
    if ERRORS.write_all(line) { 1 } else { -1 }
}
/// # Safety
/// Each text is null or ends with a zero.
#[no_mangle]
pub unsafe extern "C" fn __android_log_write(priority: c_int, tag: *const c_char, message: *const c_char) -> c_int {
    // SAFETY: The caller promises this.
    unsafe { __android_log_buf_write(MAIN, priority, tag, message) }
}
