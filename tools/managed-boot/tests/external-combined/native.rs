#![no_std]
use ddb_fixture_jni::{self as abi, Handle, Vm};
extern "system" {
    fn AMediaFormat_new() -> Handle;
    fn AMediaFormat_delete(format: Handle) -> i32;
    fn AMediaFormat_setInt32(format: Handle, key: *const core::ffi::c_char, value: i32);
    fn AMediaFormat_getInt32(format: Handle, key: *const core::ffi::c_char, out: *mut i32) -> bool;
    fn AMediaFormat_setInt64(format: Handle, key: *const core::ffi::c_char, value: i64);
    fn AMediaFormat_getInt64(format: Handle, key: *const core::ffi::c_char, out: *mut i64) -> bool;
    fn ddb_register_assets(vm: *mut Vm, unused: Handle) -> i32;
    fn ddb_register_surface(vm: *mut Vm, unused: Handle) -> i32;
    fn ddb_register_audio(vm: *mut Vm, unused: Handle) -> i32;
}
#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut Vm, reserved: Handle) -> i32 {
    let format = AMediaFormat_new();
    if format.is_null() { return -1; }
    let key = c"durationUs".as_ptr();
    let mut small = 0;
    let mut wide = 0;
    AMediaFormat_setInt32(format, key, 33);
    if !AMediaFormat_getInt32(format, key, &mut small) || small != 33 { return -1; }
    AMediaFormat_setInt64(format, key, i64::MAX);
    if AMediaFormat_getInt32(format, key, &mut small)
        || !AMediaFormat_getInt64(format, key, &mut wide) || wide != i64::MAX
        || AMediaFormat_delete(format) != 0 { return -1; }
    for registration in [ddb_register_assets, ddb_register_surface, ddb_register_audio] {
        if registration(vm, reserved) != abi::VERSION { return -1; }
    }
    abi::VERSION
}
