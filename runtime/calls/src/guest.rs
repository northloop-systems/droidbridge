//! The program that hosts an app's ARM64 libraries. Each thread that has to do with Java
//! has a partner there, which makes its calls of JNI.
#![cfg_attr(not(feature = "host"), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

mod app;
#[allow(dead_code)] // Each side uses a part.
mod link;

/// # Safety
/// The launcher starts this, with the shared file as number 5.
#[no_mangle]
pub unsafe extern "C" fn ddb_fixture_main(_: i32, _: *mut core::ffi::c_void, _: *mut core::ffi::c_void) -> i32 {
    // SAFETY: The caller promises this.
    unsafe { app::run() }
}
