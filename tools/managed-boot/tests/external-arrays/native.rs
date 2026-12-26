#![no_std]
use core::sync::atomic::{AtomicU32, Ordering};
use ddb_fixture_jni::{self as abi, Env, Handle, NativeMethod, Vm};

static COVER: AtomicU32 = AtomicU32::new(0);
fn mark(bit: u32) { COVER.fetch_or(bit, Ordering::Relaxed); }

unsafe extern "system" fn mutate_bytes(env: *mut Env, _: Handle, array: Handle) {
    if array.is_null() { mark(4); return; }
    let Some(t) = abi::table(env) else { return; };
    let (Some(length), Some(get), Some(set)) = (t.get_array_length, t.get_byte_array_region, t.set_byte_array_region) else { return; };
    let n = length(env, array);
    if n == 1 {
        let mut control = 0i8;
        get(env, array, 0, 1, &mut control);
        if control == 99 { get(env, array, 1, 1, &mut control); }
        return;
    }
    let mut input = [0i8; 3];
    if n != 3 { return; }
    get(env, array, 0, 3, input.as_mut_ptr());
    if input != [i8::MIN, 0, i8::MAX] { return; }
    let output = [i8::MAX, -1, i8::MIN];
    set(env, array, 0, 3, output.as_ptr());
    mark(1);
}

unsafe extern "system" fn mutate_ints(env: *mut Env, _: Handle, array: Handle) {
    if array.is_null() { mark(8); return; }
    let Some(t) = abi::table(env) else { return; };
    let (Some(length), Some(get), Some(set)) = (t.get_array_length, t.get_int_array_region, t.set_int_array_region) else { return; };
    let n = length(env, array);
    let mut input = [0i32; 3];
    if n != 3 { return; }
    get(env, array, 0, 3, input.as_mut_ptr());
    if input != [i32::MIN, 0, i32::MAX] { return; }
    let output = [i32::MAX, -1, i32::MIN];
    set(env, array, 0, 3, output.as_ptr());
    mark(2);
}

unsafe extern "system" fn new_bytes(env: *mut Env, _: Handle) -> Handle {
    let Some(t) = abi::table(env) else { return core::ptr::null_mut(); };
    let (Some(new), Some(length), Some(get), Some(set)) = (
        t.new_byte_array, t.get_array_length, t.get_byte_array_region, t.set_byte_array_region,
    ) else { return core::ptr::null_mut(); };
    let array = new(env, 4);
    if array.is_null() || length(env, array) != 4 { return core::ptr::null_mut(); }
    let mut zero = [1i8; 4];
    get(env, array, 0, 4, zero.as_mut_ptr());
    if zero != [0; 4] { return core::ptr::null_mut(); }
    let data = [-7i8, 0, i8::MAX, i8::MIN];
    set(env, array, 0, 4, data.as_ptr());
    mark(16);
    array
}

unsafe extern "system" fn new_ints(env: *mut Env, _: Handle) -> Handle {
    let Some(t) = abi::table(env) else { return core::ptr::null_mut(); };
    let (Some(new), Some(length), Some(get), Some(set)) = (
        t.new_int_array, t.get_array_length, t.get_int_array_region, t.set_int_array_region,
    ) else { return core::ptr::null_mut(); };
    let array = new(env, 4);
    if array.is_null() || length(env, array) != 4 { return core::ptr::null_mut(); }
    let mut zero = [1i32; 4];
    get(env, array, 0, 4, zero.as_mut_ptr());
    if zero != [0; 4] { return core::ptr::null_mut(); }
    let data = [-7i32, 0, i32::MAX, i32::MIN];
    set(env, array, 0, 4, data.as_ptr());
    mark(32);
    array
}

unsafe extern "system" fn alias_bytes(env: *mut Env, _: Handle, array: Handle) -> Handle {
    if array.is_null() { mark(256); return array; }
    let Some(t) = abi::table(env) else { return core::ptr::null_mut(); };
    let (Some(length), Some(get), Some(set), Some(same)) = (
        t.get_array_length, t.get_byte_array_region, t.set_byte_array_region, t.is_same_object,
    ) else { return core::ptr::null_mut(); };
    if length(env, array) == 1 {
        let mut control = 0i8;
        get(env, array, 0, 1, &mut control);
        if control == 66 {
            // Independently authored bad return: a non-array live class
            // reference, never an arbitrary fabricated pointer.
            if let Some(class) = t.get_object_class { return class(env, array); }
        }
        return core::ptr::null_mut();
    }
    let mut value = 0i8;
    get(env, array, 1, 1, &mut value);
    if value != -1 || same(env, array, array) == 0 { return core::ptr::null_mut(); }
    set(env, array, 1, 1, &42i8);
    mark(64);
    array
}
unsafe extern "system" fn alias_ints(env: *mut Env, _: Handle, array: Handle) -> Handle {
    if array.is_null() { mark(512); return array; }
    let Some(t) = abi::table(env) else { return core::ptr::null_mut(); };
    let (Some(get), Some(set), Some(same)) = (t.get_int_array_region, t.set_int_array_region, t.is_same_object) else { return core::ptr::null_mut(); };
    let mut value = 0i32;
    get(env, array, 1, 1, &mut value);
    if value != -1 || same(env, array, array) == 0 { return core::ptr::null_mut(); }
    set(env, array, 1, 1, &424242i32);
    mark(128);
    array
}
unsafe extern "system" fn state(_: *mut Env, _: Handle) -> i64 { COVER.load(Ordering::Relaxed) as i64 }
unsafe extern "system" fn color(_: *mut Env, _: Handle, value: i64) -> i64 {
    if COVER.load(Ordering::Relaxed) != 0x3ff { -1 } else { value ^ 0x010203 }
}

#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut Vm, _: Handle) -> i32 {
    let Some(env) = abi::env_for(vm) else { return -1; };
    let Some(t) = abi::table(env) else { return -1; };
    let (Some(find), Some(register)) = (t.find_class, t.register_natives) else { return -1; };
    let owner = find(env, c"dev/ddb/external/ArrayBridge".as_ptr());
    if owner.is_null() { return -1; }
    let methods = [
        NativeMethod { name: c"mutateBytes".as_ptr(), signature: c"([B)V".as_ptr(), function: mutate_bytes as Handle },
        NativeMethod { name: c"mutateInts".as_ptr(), signature: c"([I)V".as_ptr(), function: mutate_ints as Handle },
        NativeMethod { name: c"newBytes".as_ptr(), signature: c"()[B".as_ptr(), function: new_bytes as Handle },
        NativeMethod { name: c"newInts".as_ptr(), signature: c"()[I".as_ptr(), function: new_ints as Handle },
        NativeMethod { name: c"aliasBytes".as_ptr(), signature: c"([B)[B".as_ptr(), function: alias_bytes as Handle },
        NativeMethod { name: c"aliasInts".as_ptr(), signature: c"([I)[I".as_ptr(), function: alias_ints as Handle },
        NativeMethod { name: c"state".as_ptr(), signature: c"()J".as_ptr(), function: state as Handle },
        NativeMethod { name: c"color".as_ptr(), signature: c"(J)J".as_ptr(), function: color as Handle },
    ];
    if register(env, owner, methods.as_ptr(), methods.len() as i32) == 0 { abi::VERSION } else { -1 }
}
