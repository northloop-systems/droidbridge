#![no_std]
use core::{slice, sync::atomic::{AtomicU32, Ordering}};
use ddb_fixture_jni::{self as abi, Env, Handle, NativeMethod, Vm};

static COVER: AtomicU32 = AtomicU32::new(0);
fn mark(bit: u32) { COVER.fetch_or(bit, Ordering::Relaxed); }

unsafe fn correct_string(env: *mut Env, value: Handle) -> bool {
    if value.is_null() { return false; }
    let Some(table) = abi::table(env) else { return false; };
    let (Some(length), Some(chars), Some(release), Some(utf_length), Some(utf_chars), Some(utf_release)) = (
        table.get_string_length, table.get_string_chars, table.release_string_chars,
        table.get_string_utf_length, table.get_string_utf_chars, table.release_string_utf_chars,
    ) else { return false; };
    let expected: [u16; 5] = [0x0041, 0, 0xd83d, 0xde03, 0x005a];
    let expected_utf: [u8; 10] = [0x41, 0xc0, 0x80, 0xed, 0xa0, 0xbd, 0xed, 0xb8, 0x83, 0x5a];
    let (mut copy, mut utf_copy) = (0u8, 0u8);
    if length(env, value) != expected.len() as i32 || utf_length(env, value) != expected_utf.len() as i32 { return false; }
    let data = chars(env, value, &mut copy);
    if data.is_null() { return false; }
    let same = slice::from_raw_parts(data, expected.len()) == expected && copy == 1;
    release(env, value, data);
    let utf = utf_chars(env, value, &mut utf_copy);
    if utf.is_null() { return false; }
    let same_utf = slice::from_raw_parts(utf.cast::<u8>(), expected_utf.len()) == expected_utf
        && *utf.add(expected_utf.len()) == 0 && utf_copy == 1;
    utf_release(env, value, utf);
    same && same_utf
}

unsafe extern "system" fn string_value(env: *mut Env, _: Handle, value: Handle) {
    if value.is_null() { mark(2); }
    else if correct_string(env, value) { mark(1); }
}
unsafe extern "system" fn compound(env: *mut Env, _: Handle, value: i32, witness: Handle, wide: i64) {
    if value == i32::MIN && wide == i64::MAX && correct_string(env, witness) { mark(4); }
    if value == i32::MAX && wide == i64::MIN && witness.is_null() { mark(8); }
}
unsafe extern "system" fn ints(_: *mut Env, _: Handle, low: i32, high: i32) {
    if low == i32::MIN && high == i32::MAX { mark(16); }
}
unsafe extern "system" fn longs(_: *mut Env, _: Handle, low: i64, high: i64) {
    if low == i64::MIN && high == i64::MAX { mark(32); }
}
unsafe extern "system" fn pair_flag(_: *mut Env, _: Handle, first: i64, second: i64, flag: u8) {
    if first == i64::MIN && second == i64::MAX && flag == 1 { mark(64); }
    if first == i64::MAX && second == i64::MIN && flag == 0 { mark(128); }
}
unsafe extern "system" fn object_arg(env: *mut Env, receiver: Handle, value: Handle) {
    let Some(table) = abi::table(env) else { return; };
    let (Some(same), Some(class), Some(delete)) = (table.is_same_object, table.get_object_class, table.delete_local_ref) else { return; };
    if value.is_null() {
        if !receiver.is_null() { mark(256); }
        return;
    }
    let rc = class(env, receiver);
    let vc = class(env, value);
    if rc.is_null() || vc.is_null() { return; }
    let equal = same(env, receiver, value) != 0;
    delete(env, rc);
    delete(env, vc);
    mark(if equal { 512 } else { 1024 });
}
unsafe extern "system" fn read(_: *mut Env, _: Handle) -> i64 {
    COVER.load(Ordering::Relaxed) as i64
}
unsafe extern "system" fn advance(_: *mut Env, _: Handle, value: i64) -> i64 {
    if COVER.load(Ordering::Relaxed) != 0x7ff { return -1; }
    value ^ 0x010203
}

#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut Vm, _: Handle) -> i32 {
    let Some(env) = abi::env_for(vm) else { return -1; };
    let Some(table) = abi::table(env) else { return -1; };
    let (Some(find), Some(register)) = (table.find_class, table.register_natives) else { return -1; };
    let class = find(env, c"dev/ddb/external/NativePayload".as_ptr());
    if class.is_null() { return -1; }
    let methods = [
        NativeMethod { name: c"stringValue".as_ptr(), signature: c"(Ljava/lang/String;)V".as_ptr(), function: string_value as Handle },
        NativeMethod { name: c"compound".as_ptr(), signature: c"(ILjava/lang/String;J)V".as_ptr(), function: compound as Handle },
        NativeMethod { name: c"ints".as_ptr(), signature: c"(II)V".as_ptr(), function: ints as Handle },
        NativeMethod { name: c"longs".as_ptr(), signature: c"(JJ)V".as_ptr(), function: longs as Handle },
        NativeMethod { name: c"pairFlag".as_ptr(), signature: c"(JJZ)V".as_ptr(), function: pair_flag as Handle },
        NativeMethod { name: c"objectArg".as_ptr(), signature: c"(Ljava/lang/Object;)V".as_ptr(), function: object_arg as Handle },
        NativeMethod { name: c"read".as_ptr(), signature: c"()J".as_ptr(), function: read as Handle },
        NativeMethod { name: c"advance".as_ptr(), signature: c"(J)J".as_ptr(), function: advance as Handle },
    ];
    if register(env, class, methods.as_ptr(), methods.len() as i32) == 0 { abi::VERSION } else { -1 }
}
