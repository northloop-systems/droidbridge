#![cfg_attr(not(feature = "host"), no_std)]

use core::ffi::c_char;
use ddb_system::{ERRORS, INPUT, OUTPUT};
use ddb_fixture_jni::{self as abi, Env, Handle, Invoke, Native, NativeMethod, OnLoadFn, Vm};

#[cfg(not(feature = "host"))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! { ddb_system::abort() }

#[cfg(not(feature = "host"))]
#[no_mangle]
pub extern "C" fn rust_eh_personality() -> ! { ddb_system::abort() }

/// The next byte from the Java side.
fn byte() -> Option<u8> {
    let mut byte = [0];
    (INPUT.read(&mut byte) == Some(1)).then_some(byte[0])
}

fn emit(bytes: &[u8]) -> bool {
    OUTPUT.write_all(bytes)
}
/// For the log. Nothing can be done if that is gone.
fn complain(message: &[u8]) { let _ = ERRORS.write_all(message); }

unsafe fn equals(c: *const c_char, literal: &[u8]) -> bool {
    if c.is_null() { return false; }
    for (i, byte) in literal.iter().copied().enumerate() {
        if c.add(i).read() as u8 != byte { return false; }
    }
    true
}

fn read_name(dst: &mut [u8]) -> Option<usize> {
    for i in 0..dst.len() {
        let byte = byte()?;
        if byte == b'\n' { return Some(i); }
        if byte == 0 || i + 1 == dst.len() { return None; }
        dst[i] = byte;
    }
    None
}

mod general_guest;

#[no_mangle]
pub extern "C" fn ddb_fixture_main(_: i32, _: Handle, _: Handle) -> i32 { general_guest::run() }
