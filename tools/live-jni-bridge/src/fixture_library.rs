#![no_std]

use core::ptr;
use ddb_fixture_jni::{self as abi, BridgeFn, Env, Handle, NativeMethod, Vm};

#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut Vm, _: Handle) -> i32 {
    let Some(env) = abi::env_for(vm) else { return -1; };
    let Some(table) = abi::table(env) else { return -1; };
    let Some(find) = table.find_class else { return -1; };
    let Some(register) = table.register_natives else { return -1; };
    let class = find(env, abi::BOOT_CLASS.as_ptr().cast());
    if class.is_null() { return -1; }
    let bridge: BridgeFn = native_bridge;
    let method = NativeMethod {
        name: abi::BRIDGE_NAME.as_ptr().cast(),
        signature: abi::BRIDGE_SIG.as_ptr().cast(),
        function: bridge as Handle,
    };
    if register(env, class, &method, 1) == 0 { abi::VERSION } else { -1 }
}

#[cfg(all(authored_gles, not(authored_interaction)))]
extern "C" {
    fn ddb_draw_fixture_triangle() -> i32;
}
#[cfg(authored_interaction)]
extern "C" {
    fn ddb_graphics_session_event(event: i32) -> i32;
}
#[cfg(authored_audio)]
extern "C" {
    fn ddb_run_authored_audio() -> i32;
}


/// Called only via the dynamically registered pointer, not a JNI symbol lookup.
unsafe extern "system" fn native_bridge(env: *mut Env, class: Handle, input: i32, string: Handle) -> i32 {
    if class.is_null() || string.is_null() { return -1; }
    let Some(table) = abi::table(env) else { return -2; };
    let Some(version) = table.get_version else { return -3; };
    if version(env) != 0x0015_0000 { return -4; }
    let (Some(get_class), Some(get_method), Some(call), Some(delete)) = (
        table.get_object_class, table.get_method_id, table.call_int_method_a, table.delete_local_ref,
    ) else { return -8; };
    let string_class = get_class(env, string);
    if string_class.is_null() { return -9; }
    let method = get_method(
        env, string_class, abi::LENGTH_NAME.as_ptr().cast(), abi::LENGTH_SIG.as_ptr().cast(),
    );
    let length = if method.is_null() { -1 } else { call(env, string, method, ptr::null()) };
    delete(env, string_class);
    if length != 3 + (input & 1) { return -10; }
    #[cfg(all(authored_gles, not(authored_interaction)))]
    if ddb_draw_fixture_triangle() != 0 { return -6; }
    #[cfg(authored_interaction)]
    {
        if ddb_graphics_session_event(input) != 0 { return -6; }
        #[cfg(authored_audio)]
        if input == 18 && ddb_run_authored_audio() != 0 {
            // No callback/tick may continue with a failed transport or ended
            // authored callback context. The supervisor aborts the session.
            return -7;
        }
        return 42;
    }
    #[cfg(not(authored_interaction))]
    input.checked_add(25).unwrap_or(-5)
}

/// Read exact authored signed-split data through the same scoped capability
/// as the managed process. This witness is part of the signed fixture module.
#[cfg(authored_assets)]
#[no_mangle]
pub unsafe extern "C" fn ddb_verify_fixture_assets(
    env: *mut Env, token: Handle, calls: *const abi::AssetCalls,
) -> i32 {
    const PATH: &[u8] = b"fixture/signed-split.txt\0";
    const EXPECTED: &[u8] = b"ddb-signed-split-startup-v1\n";
    let Some(calls) = calls.as_ref() else { return -1; };
    let mut unrelated = 0u8;
    if !(calls.from_java)(env.cast(), ptr::addr_of_mut!(unrelated).cast()).is_null()
        || !(calls.from_java)(env.cast(), ptr::null_mut()).is_null()
    {
        return -2;
    }
    let manager = (calls.from_java)(env.cast(), token);
    if manager.is_null() { return -3; }
    let file = (calls.open)(manager, PATH.as_ptr().cast(), 2);
    if file.is_null() { return -4; }
    let root = (calls.open_dir)(manager, b"\0".as_ptr().cast());
    let dir = (calls.open_dir)(manager, b"fixture\0".as_ptr().cast());
    let other = (calls.open_dir)(manager, b"fixture\0".as_ptr().cast());
    let named = |p: *const core::ffi::c_char, expected: &[u8]| {
        !p.is_null() && core::ffi::CStr::from_ptr(p).to_bytes() == expected
    };
    if root.is_null() || dir.is_null() || other.is_null()
        || !(calls.open_dir)(manager, b"\0".as_ptr().cast()).is_null()
        || !(calls.next)(file).is_null() || !(calls.next)(manager).is_null()
        || (calls.read)(dir, ptr::null_mut(), 0) != -1 { return -6; }
    (calls.close)(dir);
    (calls.close_dir)(file);
    let first = (calls.next)(dir);
    if !(calls.next)(root).is_null() || !(calls.next)(root).is_null()
        || !named(first, b"palette.rgb")
        || !named((calls.next)(other), b"palette.rgb")
        || !named((calls.next)(dir), b"signed-split.txt")
        || !(calls.next)(dir).is_null() || !(calls.next)(dir).is_null() { return -7; }
    (calls.rewind)(root);
    if !(calls.next)(root).is_null() { return -8; }
    (calls.rewind)(dir);
    if !named((calls.next)(dir), b"palette.rgb") { return -8; }
    (calls.close_dir)(dir);
    let replacement = (calls.open_dir)(manager, b"fixture\0".as_ptr().cast());
    if !named((calls.next)(replacement), b"palette.rgb") { return -9; }
    (calls.close_dir)(dir);
    (calls.rewind)(dir);
    if !(calls.next)(dir).is_null() || !named((calls.next)(replacement), b"signed-split.txt") { return -9; }
    (calls.close_dir)(replacement);
    if !(calls.open_dir)(manager, PATH.as_ptr().cast()).is_null()
        || !(calls.open_dir)(manager, b"../fixture\0".as_ptr().cast()).is_null()
        || !(calls.open_dir)(file, b"fixture\0".as_ptr().cast()).is_null() { return -10; }
    // Leave root and other live to exercise detach cleanup.
    let mut bytes = [0u8; 32];
    let count = (calls.read)(file, bytes.as_mut_ptr().cast(), bytes.len());
    let matches = count == EXPECTED.len() as i32 && &bytes[..EXPECTED.len()] == EXPECTED;
    let eof = (calls.read)(file, bytes.as_mut_ptr().cast(), 1) == 0;
    (calls.close)(file);
    if matches && eof { 0 } else { -5 }
}
