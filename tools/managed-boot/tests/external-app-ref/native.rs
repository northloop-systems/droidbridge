#![no_std]
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::Relaxed};
use ddb_fixture_jni::{self as abi, Env, Handle, NativeMethod, Vm};

static COVER: AtomicU32 = AtomicU32::new(0);
static RETAINED: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(core::ptr::null_mut());

unsafe fn has_distinct_class(env: *mut Env, owner: Handle, value: Handle) -> bool {
    let Some(table) = abi::table(env) else { return false; };
    let (Some(class), Some(same), Some(delete)) =
        (table.get_object_class, table.is_same_object, table.delete_local_ref) else { return false; };
    let owner_class = class(env, owner);
    let arg_class = class(env, value);
    if owner_class.is_null() || arg_class.is_null() { return false; }
    let distinct = same(env, owner_class, arg_class) == 0;
    delete(env, owner_class);
    delete(env, arg_class);
    distinct
}

unsafe extern "system" fn token(env: *mut Env, owner: Handle, value: Handle) {
    if value.is_null() { COVER.fetch_or(1, Relaxed); }
    else if has_distinct_class(env, owner, value) { COVER.fetch_or(2, Relaxed); }
}
unsafe extern "system" fn other(env: *mut Env, owner: Handle, value: Handle) {
    if !value.is_null() && has_distinct_class(env, owner, value) { COVER.fetch_or(4, Relaxed); }
}
unsafe extern "system" fn aliases(env: *mut Env, owner: Handle, value: Handle) -> u8 {
    let Some(table) = abi::table(env) else { return 0; };
    let Some(same) = table.is_same_object else { return 0; };
    let result = same(env, owner, value);
    COVER.fetch_or(if result == 1 { 8 } else if value.is_null() { 16 } else { 32 }, Relaxed);
    result
}
unsafe extern "system" fn present(_: *mut Env, _: Handle, value: Handle) -> u8 {
    COVER.fetch_or(if value.is_null() { 64 } else { 128 }, Relaxed);
    u8::from(!value.is_null())
}
unsafe extern "system" fn retain(_: *mut Env, _: Handle, value: Handle) {
    RETAINED.store(value, Relaxed);
}
unsafe extern "system" fn use_retained(env: *mut Env, _: Handle, value: Handle) {
    if let Some(same) = abi::table(env).and_then(|t| t.is_same_object) {
        // It is invalid even when Java passes the same object in both calls.
        let _ = same(env, value, RETAINED.load(Relaxed));
    }
}
unsafe extern "system" fn bad_boolean(_: *mut Env, _: Handle, _: Handle) -> u8 { 2 }
unsafe extern "system" fn pair_distinct(env: *mut Env, _: Handle, first: Handle, second: Handle) {
    let Some(table) = abi::table(env) else { return; };
    let (Some(class), Some(same), Some(delete)) = (table.get_object_class, table.is_same_object, table.delete_local_ref) else { return; };
    let first_class = class(env, first);
    let second_class = class(env, second);
    if !first_class.is_null() && !second_class.is_null() && same(env, first_class, second_class) == 0 {
        COVER.fetch_or(256, Relaxed);
    }
    delete(env, first_class);
    delete(env, second_class);
    RETAINED.store(second, Relaxed);
}
unsafe extern "system" fn pair_alias(env: *mut Env, _: Handle, first: Handle, second: Handle) -> u8 {
    let Some(same) = abi::table(env).and_then(|t| t.is_same_object) else { return 0; };
    let result = same(env, first, second);
    COVER.fetch_or(if first.is_null() && second.is_null() { 512 } else if result == 1 { 1024 } else { 2048 }, Relaxed);
    result
}
unsafe extern "system" fn triple_alias(env: *mut Env, owner: Handle, first: Handle, second: Handle, third: Handle) -> u8 {
    let Some(same) = abi::table(env).and_then(|t| t.is_same_object) else { return 0; };
    let owner_alias = same(env, owner, first);
    let argument_alias = same(env, second, third);
    COVER.fetch_or(if owner_alias == 0 { 4096 } else if argument_alias == 0 { 8192 } else { 16384 }, Relaxed);
    owner_alias & argument_alias
}
unsafe extern "system" fn triple_distinct(env: *mut Env, _: Handle, first: Handle, second: Handle, third: Handle) {
    let Some(table) = abi::table(env) else { return; };
    let (Some(class), Some(same), Some(delete)) = (table.get_object_class, table.is_same_object, table.delete_local_ref) else { return; };
    let c1 = class(env, first);
    let c2 = class(env, second);
    let c3 = class(env, third);
    if !c1.is_null() && !c2.is_null() && !c3.is_null() && same(env, c1, c3) == 1
        && same(env, c1, c2) == 0 && same(env, first, third) == 1 && same(env, second, third) == 0 {
        delete(env, c1);
        let replacement = class(env, first);
        delete(env, first);
        if replacement != c1 && !replacement.is_null() && same(env, replacement, c3) == 1
            && same(env, third, third) == 1 { COVER.fetch_or(32768, Relaxed); }
        delete(env, replacement);
    } else {
        delete(env, c1);
    }
    delete(env, c2);
    delete(env, c3);
}
unsafe extern "system" fn class_after_deletion(env: *mut Env, _: Handle, first: Handle, _: Handle) {
    let Some(table) = abi::table(env) else { return; };
    let (Some(class), Some(same), Some(delete)) = (table.get_object_class, table.is_same_object, table.delete_local_ref) else { return; };
    let old = class(env, first);
    if old.is_null() { return; }
    delete(env, old);
    let current = class(env, first);
    if current.is_null() { return; }
    // The deleted token must be refused even if a new token for that exact
    // class was created in the same callback and still remains live.
    let _ = same(env, old, current);
    delete(env, current);
}
unsafe extern "system" fn bad_multi_boolean(_: *mut Env, _: Handle, _: Handle, _: Handle) -> u8 { 2 }
unsafe fn label_content(env: *mut Env, label: Handle) -> bool {
    let Some(table) = abi::table(env) else { return false; };
    let (Some(length), Some(utf_length), Some(chars), Some(utf_chars), Some(release), Some(release_utf)) =
        (table.get_string_length, table.get_string_utf_length, table.get_string_chars,
         table.get_string_utf_chars, table.release_string_chars, table.release_string_utf_chars) else { return false; };
    if length(env, label) != 5 || utf_length(env, label) != 11 { return false; }
    let units = chars(env, label, core::ptr::null_mut());
    let bytes = utf_chars(env, label, core::ptr::null_mut());
    if units.is_null() || bytes.is_null() { return false; }
    let expected_units = [0x41, 0, 0xe9, 0xd83d, 0xde00];
    let expected_bytes = [0x41, 0xc0, 0x80, 0xc3, 0xa9, 0xed, 0xa0, 0xbd, 0xed, 0xb8, 0x80, 0];
    let same = core::slice::from_raw_parts(units, 5) == expected_units
        && core::slice::from_raw_parts(bytes.cast::<u8>(), 12) == expected_bytes;
    release(env, label, units);
    release_utf(env, label, bytes);
    same
}
unsafe extern "system" fn label(env: *mut Env, owner: Handle, label: Handle, value: Handle) -> u8 {
    if label.is_null() && value.is_null() {
        COVER.fetch_or(131072, Relaxed); return 1;
    }
    if !label.is_null() && !value.is_null() && label_content(env, label) && has_distinct_class(env, owner, label) {
        COVER.fetch_or(65536, Relaxed); return 1;
    }
    0
}
unsafe extern "system" fn decorate(env: *mut Env, _: Handle, first: Handle, label: Handle, last: Handle) {
    let Some(table) = abi::table(env) else { return; };
    let Some(length) = table.get_string_length else { return; };
    if length(env, label) == 6 {
        if let Some(delete) = table.delete_local_ref { delete(env, label); let _ = length(env, label); }
        return;
    }
    if length(env, label) == 4 {
        if let Some(chars) = table.get_string_chars { let _ = chars(env, label, core::ptr::null_mut()); }
        return;
    }
    let Some(same) = table.is_same_object else { return; };
    if same(env, first, last) == 1 && same(env, label, last) == 0 && label_content(env, label) {
        COVER.fetch_or(262144, Relaxed);
    }
}
unsafe extern "system" fn suffix(env: *mut Env, _: Handle, first: Handle, second: Handle, label: Handle) {
    let Some(table) = abi::table(env) else { return; };
    let (Some(length), Some(utf_length), Some(same), Some(chars), Some(release)) =
        (table.get_string_length, table.get_string_utf_length, table.is_same_object, table.get_string_utf_chars, table.release_string_utf_chars) else { return; };
    if label.is_null() || same(env, first, second) == 0 { return; }
    if length(env, label) == 0 && utf_length(env, label) == 0 {
        let bytes = chars(env, label, core::ptr::null_mut());
        if !bytes.is_null() && *bytes == 0 { COVER.fetch_or(1048576, Relaxed); }
        release(env, label, bytes);
    } else if label_content(env, label) { COVER.fetch_or(524288, Relaxed); }
}
unsafe extern "system" fn retain_label(_: *mut Env, _: Handle, _: Handle, label: Handle) { RETAINED.store(label, Relaxed); }
unsafe extern "system" fn check_retained_label(env: *mut Env, _: Handle, _: Handle, _: Handle) {
    if let Some(length) = abi::table(env).and_then(|t| t.get_string_length) { let _ = length(env, RETAINED.load(Relaxed)); }
}
unsafe extern "system" fn color(_: *mut Env, _: Handle, rgb: i32) -> i32 {
    if COVER.load(Relaxed) == 2097151 { rgb ^ 0x010203 } else { -1 }
}

#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut Vm, _: Handle) -> i32 {
    let Some(env) = abi::env_for(vm) else { return -1; };
    let Some(table) = abi::table(env) else { return -1; };
    let (Some(find), Some(register)) = (table.find_class, table.register_natives) else { return -1; };
    let class = find(env, c"dev/ddb/external/RefActivity".as_ptr());
    if class.is_null() { return -1; }
    let methods = [
        NativeMethod { name: c"accept".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity$Token;)V".as_ptr(), function: token as Handle },
        NativeMethod { name: c"accept".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity$Other;)V".as_ptr(), function: other as Handle },
        NativeMethod { name: c"aliases".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity;)Z".as_ptr(), function: aliases as Handle },
        NativeMethod { name: c"present".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity$Token;)Z".as_ptr(), function: present as Handle },
        NativeMethod { name: c"retain".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity$Token;)V".as_ptr(), function: retain as Handle },
        NativeMethod { name: c"useRetained".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity$Token;)V".as_ptr(), function: use_retained as Handle },
        NativeMethod { name: c"badBoolean".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity$Token;)Z".as_ptr(), function: bad_boolean as Handle },
        NativeMethod { name: c"pair".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity$Token;Ldev/ddb/external/RefActivity$Other;)V".as_ptr(), function: pair_distinct as Handle },
        NativeMethod { name: c"pair".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity$Token;Ldev/ddb/external/RefActivity$Token;)Z".as_ptr(), function: pair_alias as Handle },
        NativeMethod { name: c"triple".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity;Ldev/ddb/external/RefActivity$Token;Ldev/ddb/external/RefActivity$Token;)Z".as_ptr(), function: triple_alias as Handle },
        NativeMethod { name: c"triple".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity$Token;Ldev/ddb/external/RefActivity$Other;Ldev/ddb/external/RefActivity$Token;)V".as_ptr(), function: triple_distinct as Handle },
        NativeMethod { name: c"classAfterDeletion".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity$Token;Ldev/ddb/external/RefActivity$Token;)V".as_ptr(), function: class_after_deletion as Handle },
        NativeMethod { name: c"badMultiBoolean".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity$Token;Ldev/ddb/external/RefActivity$Token;)Z".as_ptr(), function: bad_multi_boolean as Handle },
        NativeMethod { name: c"label".as_ptr(), signature: c"(Ljava/lang/String;Ldev/ddb/external/RefActivity$Token;)Z".as_ptr(), function: label as Handle },
        NativeMethod { name: c"decorate".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity$Token;Ljava/lang/String;Ldev/ddb/external/RefActivity$Token;)V".as_ptr(), function: decorate as Handle },
        NativeMethod { name: c"suffix".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity$Token;Ldev/ddb/external/RefActivity$Token;Ljava/lang/String;)V".as_ptr(), function: suffix as Handle },
        NativeMethod { name: c"retainLabel".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity$Token;Ljava/lang/String;)V".as_ptr(), function: retain_label as Handle },
        NativeMethod { name: c"checkRetainedLabel".as_ptr(), signature: c"(Ldev/ddb/external/RefActivity$Token;Ljava/lang/String;)V".as_ptr(), function: check_retained_label as Handle },
        NativeMethod { name: c"color".as_ptr(), signature: c"(I)I".as_ptr(), function: color as Handle },
    ];
    if register(env, class, methods.as_ptr(), methods.len() as i32) == 0 { abi::VERSION } else { -1 }
}
