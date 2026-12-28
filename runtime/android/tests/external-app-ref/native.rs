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
unsafe extern "system" fn color(_: *mut Env, _: Handle, rgb: i32) -> i32 {
    if COVER.load(Relaxed) == 255 { rgb ^ 0x010203 } else { -1 }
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
        NativeMethod { name: c"color".as_ptr(), signature: c"(I)I".as_ptr(), function: color as Handle },
    ];
    if register(env, class, methods.as_ptr(), methods.len() as i32) == 0 { abi::VERSION } else { -1 }
}
