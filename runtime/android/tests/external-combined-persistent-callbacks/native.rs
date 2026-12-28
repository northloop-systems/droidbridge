#![no_std]
use ddb_fixture_jni::{self as abi, Handle, Vm};
extern "system" {
    fn ddb_register_assets(vm: *mut Vm, unused: Handle) -> i32;
    fn ddb_register_surface(vm: *mut Vm, unused: Handle) -> i32;
    fn ddb_register_callbacks(vm: *mut Vm, unused: Handle) -> i32;
    fn ddb_register_audio(vm: *mut Vm, unused: Handle) -> i32;
}
#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut Vm, reserved: Handle) -> i32 {
    for registration in [ddb_register_assets, ddb_register_surface, ddb_register_audio, ddb_register_callbacks] {
        if registration(vm, reserved) != abi::VERSION { return -1; }
    }
    abi::VERSION
}
