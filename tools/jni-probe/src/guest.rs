#![no_std]

use core::ffi::c_void;
use ddb_jni::{JniEnv, JNI_VERSION_1_6};

extern "C" {
    fn ddb_companion_value() -> i32;
}

// Called only from our authored fixture with a valid environment and a locally
// created class token unless an explicit null/missing input is under test.
#[no_mangle]
pub unsafe extern "C" fn Java_org_northloop_ddb_ProbeActivity_nativeProbe(
    env: *mut JniEnv,
    class: *mut c_void,
    value: i32,
) -> i32 {
    if class.is_null() {
        return -203;
    }
    let Some(env_ref) = env.as_ref() else {
        return -202;
    };
    let Some(table) = env_ref.functions.as_ref() else {
        return -202;
    };
    let Some(get_version) = table.get_version else {
        return -202;
    };
    if get_version(env) != JNI_VERSION_1_6 {
        return -201;
    }
    ddb_companion_value().wrapping_add(value)
}
