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

unsafe extern "system" fn triple(env: *mut Env, _: Handle, a: i64, b: i64, c: i64, value: Handle) {
    if a == i64::MIN && b == -73 && c == i64::MAX && correct_string(env, value) { mark(1); }
    if a == i64::MAX && b == 42 && c == i64::MIN && value.is_null() { mark(2); }
}
unsafe extern "system" fn pair(env: *mut Env, _: Handle, a: i64, b: i64, value: Handle) {
    if a == i64::MIN && b == i64::MAX && correct_string(env, value) { mark(4); }
    if a == i64::MAX && b == i64::MIN && value.is_null() { mark(8); }
}
unsafe extern "system" fn dual(env: *mut Env, _: Handle, tag: i32, first: Handle, second: Handle, wide: i64) {
    let Some(table) = abi::table(env) else { return; };
    let (Some(same), Some(chars), Some(release), Some(delete), Some(length)) =
        (table.is_same_object, table.get_string_chars, table.release_string_chars, table.delete_local_ref, table.get_string_length)
        else { return; };
    if tag == 6 { delete(env, second); let _ = length(env, second); return; }
    if tag == 7 {
        let ptr = chars(env, first, core::ptr::null_mut());
        if !ptr.is_null() { release(env, second, ptr); }
        return;
    }
    if tag == i32::MIN || tag == i32::MAX {
        let is_same = same(env, first, second) != 0;
        if !correct_string(env, first) || !correct_string(env, second) { return; }
        let a = chars(env, first, core::ptr::null_mut());
        let b = chars(env, second, core::ptr::null_mut());
        if a.is_null() || b.is_null() { return; }
        let expected = [0x0041, 0, 0xd83d, 0xde03, 0x005a];
        let both = slice::from_raw_parts(a, 5) == expected && slice::from_raw_parts(b, 5) == expected;
        release(env, first, a); release(env, second, b);
        if both && tag == i32::MIN && wide == i64::MAX && is_same { mark(16); }
        if both && tag == i32::MAX && wide == i64::MIN && !is_same { mark(32); }
    } else if tag == 1 && wide == 9 && correct_string(env, first) && same(env, first, second) == 0 {
        let ptr = chars(env, second, core::ptr::null_mut());
        if !ptr.is_null() {
            if length(env, second) == 5 && slice::from_raw_parts(ptr, 5) == [0x0042,0,0xd83d,0xde03,0x0059] { mark(64); }
            release(env, second, ptr);
        }
    } else if tag == 2 && wide == -9 && first.is_null() && correct_string(env, second) { mark(128); }
    else if tag == 3 && wide == 0 && correct_string(env, first) && second.is_null() { mark(256); }
    else if tag == 4 && wide == 7 && first.is_null() && second.is_null() && same(env, first, second) != 0 { mark(512); }
}
unsafe extern "system" fn read(_: *mut Env, _: Handle) -> i64 {
    COVER.load(Ordering::Relaxed) as i64
}
unsafe extern "system" fn advance(_: *mut Env, _: Handle, value: i64) -> i64 {
    if COVER.load(Ordering::Relaxed) != 0x3ff { return -1; }
    value ^ 0x010203
}

#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut Vm, _: Handle) -> i32 {
    let Some(env) = abi::env_for(vm) else { return -1; };
    let Some(table) = abi::table(env) else { return -1; };
    let (Some(find), Some(register)) = (table.find_class, table.register_natives) else { return -1; };
    let class = find(env, c"dev/ddb/external/MultiStringBridge".as_ptr());
    if class.is_null() { return -1; }
    let methods = [
        NativeMethod { name: c"triple".as_ptr(), signature: c"(JJJLjava/lang/String;)V".as_ptr(), function: triple as Handle },
        NativeMethod { name: c"pair".as_ptr(), signature: c"(JJLjava/lang/String;)V".as_ptr(), function: pair as Handle },
        NativeMethod { name: c"dual".as_ptr(), signature: c"(ILjava/lang/String;Ljava/lang/String;J)V".as_ptr(), function: dual as Handle },
        NativeMethod { name: c"read".as_ptr(), signature: c"()J".as_ptr(), function: read as Handle },
        NativeMethod { name: c"advance".as_ptr(), signature: c"(J)J".as_ptr(), function: advance as Handle },
    ];
    if register(env, class, methods.as_ptr(), methods.len() as i32) == 0 { abi::VERSION } else { -1 }
}
