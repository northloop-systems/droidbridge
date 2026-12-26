#![no_std]

use core::{ffi::{c_char, c_void}, panic::PanicInfo, ptr::{self, null_mut}};
use ddb_fixture_jni::{self as abi, BridgeFn, Env, Handle, Invoke, Native, NativeMethod, OnLoadFn, Vm};

extern "C" {
    fn read(fd: i32, buffer: *mut u8, count: usize) -> isize;
    fn write(fd: i32, buffer: *const u8, count: usize) -> isize;
    fn abort() -> !;
    fn dlopen(file: *const u8, mode: i32) -> Handle;
    fn dlsym(handle: Handle, symbol: *const u8) -> Handle;
}

#[panic_handler]
fn panic(_: &PanicInfo<'_>) -> ! { unsafe { abort() } }

#[no_mangle]
pub extern "C" fn rust_eh_personality() -> ! { unsafe { abort() } }

fn decimal() -> Option<i32> {
    let mut value = 0i32;
    for index in 0..10 {
        let mut byte = 0u8;
        if unsafe { read(0, &mut byte, 1) } != 1 { return None; }
        if byte == b'\n' { return if index == 0 { None } else { Some(value) }; }
        if !byte.is_ascii_digit() { return None; }
        value = value.checked_mul(10)?.checked_add(i32::from(byte - b'0'))?;
    }
    None
}

fn emit(bytes: &[u8]) -> bool {
    unsafe { write(1, bytes.as_ptr(), bytes.len()) == bytes.len() as isize }
}

unsafe fn equals(c: *const c_char, literal: &[u8]) -> bool {
    if c.is_null() { return false; }
    for (i, byte) in literal.iter().copied().enumerate() {
        if c.add(i).read() as u8 != byte { return false; }
    }
    true
}

#[repr(C)]
struct GuestEnv {
    prefix: Env,
    native: Option<BridgeFn>,
    class: u8,
    string: u8,
    object_class: u8,
    length_method: u8,
    #[cfg(authored_assets)]
    bound_asset: u8,
    class_live: bool,
    active: bool,
    callbacks: u32,
}

#[repr(C)]
struct GuestVm {
    prefix: Vm,
    env: *mut Env,
}

unsafe extern "system" fn get_env(vm: *mut Vm, env: *mut Handle, version: i32) -> i32 {
    if env.is_null() || version != abi::VERSION { return -3; }
    let state = &*vm.cast::<GuestVm>();
    env.write(state.env.cast());
    0
}

unsafe extern "system" fn guest_get_version(env: *mut Env) -> i32 {
    let state = &mut *env.cast::<GuestEnv>();
    if !state.active || !emit(b"GET_VERSION\n") { return -1; }
    state.callbacks += 1;
    decimal().unwrap_or(-1)
}

unsafe extern "system" fn find_class(env: *mut Env, name: *const c_char) -> Handle {
    let state = &mut *env.cast::<GuestEnv>();
    if state.active || !equals(name, abi::BOOT_CLASS) { return null_mut(); }
    ptr::addr_of_mut!(state.class).cast()
}

unsafe extern "system" fn register(
    env: *mut Env, class: Handle, methods: *const NativeMethod, count: i32,
) -> i32 {
    let state = &mut *env.cast::<GuestEnv>();
    if state.active || state.native.is_some() || class != ptr::addr_of_mut!(state.class).cast() || count != 1 {
        return -1;
    }
    let Some(method) = methods.as_ref() else { return -1; };
    if method.function.is_null() || !equals(method.name, abi::BRIDGE_NAME)
        || !equals(method.signature, abi::BRIDGE_SIG)
        || !emit(b"GUEST_REGISTER nativeBridge (ILjava/lang/String;)I\n") || decimal() != Some(1)
    {
        return -1;
    }
    // This pointer is selected by the admitted guest library, never by the host.
    state.native = Some(core::mem::transmute::<Handle, BridgeFn>(method.function));
    0
}

unsafe extern "system" fn get_object_class(env: *mut Env, object: Handle) -> Handle {
    let state = &mut *env.cast::<GuestEnv>();
    if !state.active || state.class_live || object != ptr::addr_of_mut!(state.string).cast()
        || !emit(b"GET_OBJECT_CLASS\n") || decimal() != Some(1)
    { return null_mut(); }
    state.class_live = true;
    ptr::addr_of_mut!(state.object_class).cast()
}

unsafe extern "system" fn get_method(
    env: *mut Env, class: Handle, name: *const c_char, signature: *const c_char,
) -> Handle {
    let state = &mut *env.cast::<GuestEnv>();
    if !state.active || !state.class_live || class != ptr::addr_of_mut!(state.object_class).cast()
        || !equals(name, abi::LENGTH_NAME) || !equals(signature, abi::LENGTH_SIG)
        || !emit(b"GET_METHOD_ID length ()I\n") || decimal() != Some(1)
    { return null_mut(); }
    ptr::addr_of_mut!(state.length_method).cast()
}

unsafe extern "system" fn call_int(env: *mut Env, object: Handle, method: Handle, args: *const c_void) -> i32 {
    let state = &mut *env.cast::<GuestEnv>();
    if !state.active || !state.class_live || !args.is_null() || object != ptr::addr_of_mut!(state.string).cast()
        || method != ptr::addr_of_mut!(state.length_method).cast() || !emit(b"CALL_INT_METHOD_A\n")
    { return -1; }
    decimal().unwrap_or(-1)
}

unsafe extern "system" fn delete_local(env: *mut Env, object: Handle) {
    let state = &mut *env.cast::<GuestEnv>();
    if state.active && object == ptr::addr_of_mut!(state.object_class).cast() {
        state.class_live = false;
    }
}

#[no_mangle]
pub extern "C" fn ddb_fixture_main(_: i32, _: Handle, _: Handle) -> i32 {
    #[cfg(authored_interaction)]
    const CALLS: usize = 10;
    #[cfg(not(authored_interaction))]
    const CALLS: usize = 1;
    let functions = Native {
        reserved: [null_mut(); 4], get_version: Some(guest_get_version), slot5: null_mut(),
        find_class: Some(find_class), slots7_22: [null_mut(); 16], delete_local_ref: Some(delete_local),
        slots24_30: [null_mut(); 7], get_object_class: Some(get_object_class), is_instance_of: None,
        get_method_id: Some(get_method), slots34_35: [null_mut(); 2], call_object_method_a: None,
        slots37_50: [null_mut(); 14], call_int_method_a: Some(call_int),
        slots52_112: [null_mut(); 61], get_static_method_id: None, slots114_214: [null_mut(); 101],
        register_natives: Some(register), unregister_natives: None, slots217_227: [null_mut(); 11],
        exception_check: None,
    };
    let mut state = GuestEnv {
        prefix: Env { slots: &functions }, class: 0, string: 0, object_class: 0,
        length_method: 0,
        #[cfg(authored_assets)]
        bound_asset: 0,
        class_live: false, native: None, active: false, callbacks: 0,
    };
    let env = ptr::addr_of_mut!(state.prefix);
    let invoke = Invoke { unused: [null_mut(); 6], get_env: Some(get_env) };
    let mut vm = GuestVm { prefix: Vm { slots: &invoke }, env };
    let asset_mode = match decimal() {
        Some(1) => false,
        #[cfg(authored_assets)]
        Some(2) => true,
        _ => return 9,
    };
    // Only the authored, signature-verified fixture library from test staging is mounted.
    let library = unsafe { dlopen(b"/fixture/libddb_fixture_jni.so\0".as_ptr(), 2) };
    if library.is_null() { return 5; }
    let symbol = unsafe { dlsym(library, b"JNI_OnLoad\0".as_ptr()) };
    if symbol.is_null() { return 6; }
    let on_load: OnLoadFn = unsafe { core::mem::transmute(symbol) };
    if unsafe { on_load(ptr::addr_of_mut!(vm.prefix), null_mut()) } != abi::VERSION { return 7; }
    let Some(method) = state.native else { return 8; };
    if asset_mode {
        #[cfg(authored_assets)]
        if !unsafe { probe_bound_asset(library, env, ptr::addr_of_mut!(state.bound_asset).cast()) } {
            return 10;
        }
        #[cfg(not(authored_assets))]
        return 10;
    }
    for index in 0..CALLS {
        let Some(input) = decimal() else { return 2; };
        state.active = true;
        let result = unsafe {
            method(env, ptr::addr_of_mut!(state.class).cast(), input, ptr::addr_of_mut!(state.string).cast())
        };
        state.active = false;
        if result != 42 || state.class_live || state.callbacks as usize != index + 1 || !emit(b"GUEST_RESULT 42\n") {
            return 3;
        }
    }
    0
}


#[cfg(authored_assets)]
unsafe fn probe_bound_asset(library: Handle, env: *mut Env, token: Handle) -> bool {
    use ddb_asset_abi::{
        AAssetManager_fromJava, AAssetManager_open, AAsset_close, AAsset_read,
        inherited_pipe::{ddb_attach_inherited_asset_service, ddb_detach_inherited_asset_service},
    };
    // The supervisor only acknowledges guest registration for the explicit
    // asset mode while the real HotSpot AssetManager local ref is live in
    // this bootstrap call. The guest token is scoped to this single probe;
    // it is not the JVM reference, nor accepted in any later JNI call.
    let symbol = dlsym(library, b"ddb_verify_fixture_assets\0".as_ptr());
    if symbol.is_null() { return false; }
    let verify: abi::AssetProbeFn = core::mem::transmute(symbol);
    let manager = ddb_attach_inherited_asset_service(token);
    if manager.is_null() { return false; }

    let calls = abi::AssetCalls {
        from_java: AAssetManager_fromJava,
        open: AAssetManager_open,
        read: AAsset_read,
        close: AAsset_close,
        open_dir: ddb_asset_abi::AAssetManager_openDir,
        next: ddb_asset_abi::AAssetDir_getNextFileName,
        rewind: ddb_asset_abi::AAssetDir_rewind,
        close_dir: ddb_asset_abi::AAssetDir_close,
    };
    let success = verify(env, token, &calls) == 0;
    let closed = ddb_detach_inherited_asset_service(manager) == 0;
    let revoked = AAssetManager_fromJava(env.cast(), token).is_null();
    success && closed && revoked && emit(b"GUEST_ASSET_REF_VERIFIED\n")
}
