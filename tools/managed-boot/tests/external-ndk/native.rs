#![no_std]
use core::{ffi::{c_char, c_void}, sync::atomic::{AtomicI32, Ordering}};
use ddb_fixture_jni::{self as abi, Env, Handle, NativeMethod, Vm};

static STATE: AtomicI32 = AtomicI32::new(17);

extern "C" {
    fn external_color_transform(value: i32, density: i32, orientation: i32) -> i32;
    fn AConfiguration_new() -> *mut c_void;
    fn AConfiguration_delete(config: *mut c_void);
    fn AConfiguration_setDensity(config: *mut c_void, density: i32);
    fn AConfiguration_setOrientation(config: *mut c_void, orientation: i32);
    fn AConfiguration_getDensity(config: *mut c_void) -> i32;
    fn AConfiguration_getOrientation(config: *mut c_void) -> i32;
    fn __android_log_write(priority: i32, tag: *const c_char, text: *const c_char) -> i32;
}

unsafe extern "system" fn sample(_: *mut Env, _: Handle) -> i32 {
    STATE.load(Ordering::Relaxed)
}

unsafe extern "system" fn advance(_: *mut Env, _: Handle, value: i32) -> i32 {
    if !(0..=0x00ff_ffff).contains(&value) {
        return -1;
    }
    let config = AConfiguration_new();
    if config.is_null() {
        return -2;
    }
    let want_density = (value & 255) + 100;
    let want_orientation = ((value >> 8) & 1) + 1;
    AConfiguration_setDensity(config, want_density);
    AConfiguration_setOrientation(config, want_orientation);
    let density = AConfiguration_getDensity(config);
    let orientation = AConfiguration_getOrientation(config);
    AConfiguration_delete(config);
    if density != want_density || orientation != want_orientation
        || AConfiguration_getDensity(config) != -1
    {
        return -3;
    }
    let next = external_color_transform(value, density, orientation);
    if next < 0 || __android_log_write(4, c"DDB-external-ndk".as_ptr(),
            c"native helper and configuration accepted".as_ptr()) <= 0
    {
        return -4;
    }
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
