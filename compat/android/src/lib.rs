//! Android's `libandroid.so`, as far as apps need it here: configurations, windows,
//! assets, loopers and sensors. Apps get numbers for all of these, never addresses, so
//! a wrong or an old one is an error and nothing worse.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
mod broker;
mod table;
pub mod assets;
pub mod configuration;
pub mod looper;
pub mod sensors;
pub mod window;
use core::ffi::c_void;

/// What an app has for an object, and what Java's references look like here.
pub type Handle = *mut c_void;

/// Write what the caller asked for, if it did.
///
/// # Safety
/// `to` is null or a place for the value.
unsafe fn put<T>(to: *mut T, value: T) {
    // SAFETY: The caller promises this.
    if !to.is_null() { unsafe { to.write(value) } }
}
