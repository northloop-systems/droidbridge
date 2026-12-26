//! Deliberately limited Android native logging ABI for synthetic guests.
//!
//! The only destination is a discard sink: an accepted write returns 1 without
//! reading either C string or doing any I/O. See the liblog probe README for the
//! API subset and differences from Android.

#![no_std]

use core::ffi::{c_char, c_int};
use core::sync::atomic::{AtomicI32, Ordering};

const DEFAULT: c_int = 1;
const VERBOSE: c_int = 2;
const FATAL: c_int = 7;
const SILENT: c_int = 8;
const LOG_ID_MAIN: c_int = 0;
const NOT_WRITTEN: c_int = -1; // -EPERM on Linux/Android.

static MINIMUM: AtomicI32 = AtomicI32::new(DEFAULT);

fn output_priority(priority: c_int) -> bool {
    (VERBOSE..=FATAL).contains(&priority)
}

fn threshold(priority: c_int) -> bool {
    (VERBOSE..=SILENT).contains(&priority)
}

#[no_mangle]
pub extern "C" fn __android_log_write(
    priority: c_int,
    tag: *const c_char,
    text: *const c_char,
) -> c_int {
    __android_log_buf_write(LOG_ID_MAIN, priority, tag, text)
}

#[no_mangle]
pub extern "C" fn __android_log_buf_write(
    buffer: c_int,
    priority: c_int,
    tag: *const c_char,
    text: *const c_char,
) -> c_int {
    if buffer != LOG_ID_MAIN
        || text.is_null()
        || __android_log_is_loggable(priority, tag, VERBOSE) == 0
    {
        return NOT_WRITTEN;
    }
    // Never read or format guest strings, buffer payloads or forward to a logger.
    1
}

#[no_mangle]
pub extern "C" fn __android_log_is_loggable(
    priority: c_int,
    _tag: *const c_char,
    default_priority: c_int,
) -> c_int {
    if !output_priority(priority) {
        return 0;
    }
    let minimum = MINIMUM.load(Ordering::Relaxed);
    let effective = if minimum == DEFAULT {
        default_priority
    } else {
        minimum
    };
    c_int::from(threshold(effective) && priority >= effective)
}

#[no_mangle]
pub extern "C" fn __android_log_get_minimum_priority() -> c_int {
    MINIMUM.load(Ordering::Relaxed)
}

#[no_mangle]
pub extern "C" fn __android_log_set_minimum_priority(priority: c_int) -> c_int {
    if priority != DEFAULT && !threshold(priority) {
        return MINIMUM.load(Ordering::Relaxed);
    }
    MINIMUM.swap(priority, Ordering::Relaxed)
}
