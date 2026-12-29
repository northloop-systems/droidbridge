//! The prefix of the JNI C ABI used by DDB's authored fixture.
//!
//! This is not a complete JNIEnv table or a Java VM. The fixture may call only
//! the implemented GetVersion slot, and its class handle is opaque and local.

use core::ffi::c_void;

pub const JNI_VERSION_1_6: i32 = 0x0001_0006;

pub type GetVersionFn = unsafe extern "C" fn(env: *mut JniEnv) -> i32;
pub type IntProbeMethod =
    unsafe extern "C" fn(env: *mut JniEnv, class: *mut c_void, value: i32) -> i32;

#[repr(C)]
pub struct NativeInterfacePrefix {
    pub reserved: [*const c_void; 4],
    pub get_version: Option<GetVersionFn>,
}

/// C JNI's JNIEnv* points to an interface-table pointer at offset zero.
#[repr(C)]
pub struct JniEnv {
    pub functions: *const NativeInterfacePrefix,
}

// The layout that JNI gives them, checked whenever this is built.
const _: () = {
    use core::mem::{offset_of, size_of};
    let pointer = size_of::<*const c_void>();
    assert!(offset_of!(JniEnv, functions) == 0 && size_of::<JniEnv>() == pointer);
    assert!(offset_of!(NativeInterfacePrefix, get_version) == 4 * pointer && size_of::<NativeInterfacePrefix>() == 5 * pointer);
};
