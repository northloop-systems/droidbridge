//! The program that hosts an app's ARM64 libraries. It gives them a Java side,
//! most of which it answers itself, and does what the real one asks through a pipe.
#![cfg_attr(not(feature = "host"), no_std)]

use core::ffi::{c_char, CStr};
use ddb_system::{ERRORS, INPUT};
use ddb_fixture_jni::{self as abi, Env, Handle, Invoke, Native, OnLoadFn, Vm};

#[cfg(not(feature = "host"))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! { ddb_system::abort() }

#[cfg(not(feature = "host"))]
#[no_mangle]
pub extern "C" fn rust_eh_personality() -> ! { ddb_system::abort() }

/// A line for the log. Nothing can be done if that is gone.
fn complain(message: &str) {
    let _ = ERRORS.write_all(message.as_bytes());
    let _ = ERRORS.write_all(b"\n");
}

/// Text from the app, without its zero. Null counts as empty.
unsafe fn bytes<'a>(text: *const c_char) -> &'a [u8] {
    if text.is_null() { &[] } else { CStr::from_ptr(text).to_bytes() }
}
unsafe fn equals(text: *const c_char, other: &CStr) -> bool { !text.is_null() && CStr::from_ptr(text) == other }

/// One line from the Java side. Returns its length.
fn read_name(to: &mut [u8]) -> Option<usize> {
    for (i, to) in to.iter_mut().enumerate() {
        let mut byte = [0];
        if INPUT.read(&mut byte) != Some(1) { return None; }
        match byte[0] {
            b'\n' => return Some(i),
            0 => return None,
            byte => *to = byte,
        }
    }
    None
}

mod general_guest;

#[no_mangle]
pub extern "C" fn ddb_fixture_main(_: i32, _: Handle, _: Handle) -> i32 { general_guest::run() }
