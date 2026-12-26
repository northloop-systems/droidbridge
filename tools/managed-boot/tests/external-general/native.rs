#![no_std]
use core::sync::atomic::{AtomicI64, Ordering};
use ddb_fixture_jni::{self as abi, Env, Handle, NativeMethod, Vm};

static STATE: AtomicI64 = AtomicI64::new(0x1234_5678_0000_0011);

unsafe fn valid_receiver(env: *mut Env, receiver: Handle) -> bool {
    let Some(table) = abi::table(env) else { return false; };
    let Some(class) = table.get_object_class else { return false; };
    if receiver.is_null() { return false; }
    let object_class = class(env, receiver);
    if object_class.is_null() { return false; }
    if let Some(delete) = table.delete_local_ref { delete(env, object_class); }
    true
}
unsafe extern "system" fn read(env: *mut Env, receiver: Handle) -> i64 {
    if !valid_receiver(env, receiver) { return -1; }
    STATE.load(Ordering::Relaxed)
}
unsafe extern "system" fn advance(env: *mut Env, receiver: Handle, input: i64) -> i64 {
    if !valid_receiver(env, receiver) { return -1; }
    let result = input ^ 0x01_02_03;
    STATE.store(result, Ordering::Relaxed);
    result
}
unsafe extern "system" fn toggle(env: *mut Env, receiver: Handle, input: u8) -> u8 {
    u8::from(valid_receiver(env, receiver) && input == 0)
}
unsafe extern "system" fn reset(env: *mut Env, receiver: Handle) {
    if valid_receiver(env, receiver) {
        STATE.store(0x1234_5678_0000_0011, Ordering::Relaxed);
    }
}
unsafe extern "system" fn other_read(_: *mut Env, class: Handle) -> i64 {
    if class.is_null() { -1 } else { 0x2345_6789_0000_0017 }
}

#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut Vm, _: Handle) -> i32 {
    let Some(env) = abi::env_for(vm) else { return -1; };
    let Some(table) = abi::table(env) else { return -1; };
    let (Some(find), Some(register)) = (table.find_class, table.register_natives) else { return -1; };
    let first = find(env, c"dev/ddb/external/NativeState".as_ptr());
    let second = find(env, c"dev/ddb/external/NativeRead".as_ptr());
    if first.is_null() || second.is_null() || first == second { return -1; }
    let methods = [
        NativeMethod { name: c"read".as_ptr(), signature: c"()J".as_ptr(), function: read as Handle },
        NativeMethod { name: c"advance".as_ptr(), signature: c"(J)J".as_ptr(), function: advance as Handle },
        NativeMethod { name: c"toggle".as_ptr(), signature: c"(Z)Z".as_ptr(), function: toggle as Handle },
        NativeMethod { name: c"reset".as_ptr(), signature: c"()V".as_ptr(), function: reset as Handle },
    ];
    let other = [NativeMethod { name: c"read".as_ptr(), signature: c"()J".as_ptr(), function: other_read as Handle }];
    if register(env, first, methods.as_ptr(), methods.len() as i32) == 0
        && register(env, second, other.as_ptr(), 1) == 0 { abi::VERSION } else { -1 }
}
