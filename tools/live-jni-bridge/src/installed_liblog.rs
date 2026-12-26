//! Installed-native scalar mode: real bounded Android logging over guest stderr.
//! The protocol runs on stdout; no arbitrary guest pointer leaves this process.
#![no_std]

use core::{
    ffi::{c_char, c_int, c_void},
    ptr,
    sync::atomic::{AtomicI32, AtomicUsize, Ordering},
};

const DEFAULT: c_int = 1;
const VERBOSE: c_int = 2;
const FATAL: c_int = 7;
const SILENT: c_int = 8;
const LOG_ID_MAIN: c_int = 0;
const NOT_WRITTEN: c_int = -1;
const MAX_TAG: usize = 128;
const MAX_TEXT: usize = 1024;
const MAX_BYTES: usize = 128 * 1024;
static MINIMUM: AtomicI32 = AtomicI32::new(DEFAULT);
static LEFT: AtomicUsize = AtomicUsize::new(MAX_BYTES);

extern "C" {
    fn write(fd: c_int, bytes: *const c_void, n: usize) -> isize;
}

fn accepted(priority: c_int, default_priority: c_int) -> bool {
    let minimum = MINIMUM.load(Ordering::Relaxed);
    let effective = if minimum == DEFAULT { default_priority } else { minimum };
    (VERBOSE..=FATAL).contains(&priority)
        && (VERBOSE..=SILENT).contains(&effective)
        && priority >= effective
}

#[no_mangle]
pub extern "C" fn __android_log_is_loggable(
    priority: c_int,
    _tag: *const c_char,
    default_priority: c_int,
) -> c_int {
    c_int::from(accepted(priority, default_priority))
}

#[no_mangle]
pub extern "C" fn __android_log_get_minimum_priority() -> c_int {
    MINIMUM.load(Ordering::Relaxed)
}

#[no_mangle]
pub extern "C" fn __android_log_set_minimum_priority(priority: c_int) -> c_int {
    if priority != DEFAULT && !(VERBOSE..=SILENT).contains(&priority) {
        return MINIMUM.load(Ordering::Relaxed);
    }
    MINIMUM.swap(priority, Ordering::Relaxed)
}

// The caller owns its C strings. Read at most one byte beyond the advertised
// payload cap, which must be its NUL; escape control bytes so an app cannot
// impersonate extra log records or inject terminal control sequences.
unsafe fn copy_text(
    source: *const c_char,
    max: usize,
    line: &mut [u8],
    used: &mut usize,
) -> bool {
    if source.is_null() {
        return false;
    }
    for index in 0..=max {
        let ch = ptr::read(source.add(index)) as u8;
        if ch == 0 {
            return true;
        }
        if index == max || *used == line.len() {
            return false;
        }
        ptr::write(line.as_mut_ptr().add(*used), if (32..127).contains(&ch) { ch } else { b'?' });
        *used += 1;
    }
    false
}

fn append(line: &mut [u8], used: &mut usize, bytes: &[u8]) -> bool {
    if *used > line.len() || bytes.len() > line.len() - *used {
        return false;
    }
    // The checked destination extent is disjoint from the caller's literal.
    unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), line.as_mut_ptr().add(*used), bytes.len()) };
    *used += bytes.len();
    true
}

fn reserve(bytes: usize) -> bool {
    LEFT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |left| left.checked_sub(bytes)).is_ok()
}

/// # Safety
/// Non-null text and tag must reference valid NUL-terminated guest strings.
#[no_mangle]
pub unsafe extern "C" fn __android_log_buf_write(
    buffer: c_int,
    priority: c_int,
    tag: *const c_char,
    text: *const c_char,
) -> c_int {
    if buffer != LOG_ID_MAIN || !accepted(priority, VERBOSE) || text.is_null() {
        return NOT_WRITTEN;
    }
    let mut line = [0u8; MAX_TAG + MAX_TEXT + 32];
    let mut used = 0;
    if !append(&mut line, &mut used, b"[DDB android log ")
        || !append(&mut line, &mut used, &[b'0' + priority as u8])
        || !append(&mut line, &mut used, b"] ")
    {
        return NOT_WRITTEN;
    }
    if tag.is_null() {
        if !append(&mut line, &mut used, b"null") {
            return NOT_WRITTEN;
        }
    } else if !copy_text(tag, MAX_TAG, &mut line, &mut used) {
        return NOT_WRITTEN;
    }
    if !append(&mut line, &mut used, b": ")
        || !copy_text(text, MAX_TEXT, &mut line, &mut used)
        || !append(&mut line, &mut used, b"\n")
    {
        return NOT_WRITTEN;
    }
    if !reserve(used) {
        return NOT_WRITTEN;
    }
    let mut sent = 0;
    while sent < used {
        let n = write(2, line.as_ptr().add(sent).cast(), used - sent);
        if n <= 0 || n as usize > used - sent {
            return NOT_WRITTEN;
        }
        sent += n as usize;
    }
    1
}

/// # Safety
/// Non-null text and tag must reference valid NUL-terminated guest strings.
#[no_mangle]
pub unsafe extern "C" fn __android_log_write(
    priority: c_int,
    tag: *const c_char,
    text: *const c_char,
) -> c_int {
    __android_log_buf_write(LOG_ID_MAIN, priority, tag, text)
}
