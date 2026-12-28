#![no_std]
use core::sync::atomic::{AtomicI32, Ordering};
use ddb_fixture_jni::{self as abi, Env, Handle, NativeMethod, Vm};

static STATE: AtomicI32 = AtomicI32::new(17);

unsafe extern "system" fn sample(_: *mut Env, _: Handle) -> i32 {
    STATE.load(Ordering::Relaxed)
}
unsafe extern "system" fn advance(_: *mut Env, _: Handle, value: i32) -> i32 {
    let next = value ^ 0x010203;
    STATE.store(next, Ordering::Relaxed);
    next
}
unsafe extern "system" fn reset(_: *mut Env, _: Handle) {
    STATE.store(17, Ordering::Relaxed);
}
#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut Vm, _: Handle) -> i32 {
    let Some(env) = abi::env_for(vm) else { return -1; };
    let Some(table) = abi::table(env) else { return -1; };
    let (Some(find), Some(register)) = (table.find_class, table.register_natives) else { return -1; };
    let class = find(env, c"dev/ddb/external/NativeActivity".as_ptr());
    if class.is_null() { return -1; }
    let methods = [
        NativeMethod { name: c"sample".as_ptr(), signature: c"()I".as_ptr(), function: sample as Handle },
        NativeMethod { name: c"advance".as_ptr(), signature: c"(I)I".as_ptr(), function: advance as Handle },
        NativeMethod { name: c"reset".as_ptr(), signature: c"()V".as_ptr(), function: reset as Handle },
    ];
    if register(env, class, methods.as_ptr(), 3) == 0 { abi::VERSION } else { -1 }
}
