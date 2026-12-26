#![no_std]

use core::ffi::{c_char, c_int};
use core::ptr;

extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    fn __android_log_buf_write(
        buffer: c_int,
        priority: c_int,
        tag: *const c_char,
        text: *const c_char,
    ) -> c_int;
    fn __android_log_is_loggable(
        priority: c_int,
        tag: *const c_char,
        default_priority: c_int,
    ) -> c_int;
    fn __android_log_get_minimum_priority() -> c_int;
    fn __android_log_set_minimum_priority(priority: c_int) -> c_int;
}

#[no_mangle]
pub extern "C" fn ddb_liblog_driver() -> c_int {
    let tag = c"ddb-synthetic".as_ptr();
    // No arguments, so interpreting this as a host format string would be wrong.
    let text = c"DDB_GUEST_MUST_NOT_LEAK %n %s %p".as_ptr();
    let unreadable = ptr::without_provenance::<c_char>(1);
    let null = ptr::null();
    // SAFETY: the shim only compares pointer values and never dereferences.
    unsafe {
        if __android_log_get_minimum_priority() != 1
            || __android_log_write(4, tag, text) != 1
            || __android_log_buf_write(0, 2, null, unreadable) != 1
            || __android_log_is_loggable(4, unreadable, 5) != 0
        {
            return 10;
        }
        if __android_log_write(4, unreadable, null) != -1
            || __android_log_buf_write(1, 4, tag, text) != -1
            || __android_log_write(8, tag, text) != -1
            || __android_log_write(-1, tag, text) != -1
        {
            return 11;
        }
        if __android_log_set_minimum_priority(5) != 1
            || __android_log_get_minimum_priority() != 5
            || __android_log_is_loggable(5, tag, 8) != 1
            || __android_log_write(4, tag, text) != -1
            || __android_log_write(5, unreadable, unreadable) != 1
            || __android_log_set_minimum_priority(100) != 5
            || __android_log_get_minimum_priority() != 5
        {
            return 12;
        }
        if __android_log_set_minimum_priority(8) != 5
            || __android_log_write(7, tag, text) != -1
            || __android_log_set_minimum_priority(1) != 8
            || __android_log_write(2, tag, text) != 1
        {
            return 13;
        }
    }
    0
}
