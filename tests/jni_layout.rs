use std::{
    ffi::c_void,
    mem::{offset_of, size_of},
};

use droidbridge::jni::{JniEnv, NativeInterfacePrefix, JNI_VERSION_1_6};

#[test]
fn get_version_is_slot_four_with_env_pointer_at_offset_zero() {
    let ptr = size_of::<*const c_void>();
    assert_eq!(offset_of!(JniEnv, functions), 0);
    assert_eq!(size_of::<JniEnv>(), ptr);
    assert_eq!(offset_of!(NativeInterfacePrefix, get_version), 4 * ptr);
    assert_eq!(size_of::<NativeInterfacePrefix>(), 5 * ptr);
    assert_eq!(JNI_VERSION_1_6, 0x0001_0006);
}
