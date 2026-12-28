#![no_std]

use core::sync::atomic::{AtomicBool, Ordering};

static INITIALIZED: AtomicBool = AtomicBool::new(false);

extern "C" fn initialize() {
    INITIALIZED.store(true, Ordering::Release);
}

#[used]
#[link_section = ".init_array"]
static INITIALIZER: extern "C" fn() = initialize;

/// A real native dependency must run its constructor before the JNI module
/// calls it. The result depends on the callback input and Java string length.
#[no_mangle]
pub extern "C" fn ddb_fixture_helper(input: i32, length: i32) -> i32 {
    if !INITIALIZED.load(Ordering::Acquire) || length != 3 + (input & 1) {
        return -1;
    }
    input.checked_add(25).unwrap_or(-1)
}
