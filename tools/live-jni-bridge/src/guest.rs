#![no_std]

use core::{ffi::{c_char, c_void}, panic::PanicInfo, ptr::{self, null_mut}};
use ddb_fixture_jni::{self as abi, BridgeFn, Env, Handle, Invoke, Native, NativeMethod, OnLoadFn, Vm};

extern "C" {
    fn read(fd: i32, buffer: *mut u8, count: usize) -> isize;
    fn write(fd: i32, buffer: *const u8, count: usize) -> isize;
    fn abort() -> !;
    fn gettid() -> i32;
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

fn read_name(dst: &mut [u8]) -> Option<usize> {
    for i in 0..dst.len() {
        let mut byte = 0;
        if unsafe { read(0, &mut byte, 1) } != 1 { return None; }
        if byte == b'\n' { return Some(i); }
        if byte == 0 || i + 1 == dst.len() { return None; }
        dst[i] = byte;
    }
    None
}

unsafe fn matches_name(c: *const c_char, name: &[u8]) -> bool {
    let Some(end) = name.iter().position(|&b| b == 0) else { return false; };
    equals(c, &name[..=end])
}

#[repr(C)]
struct GuestEnv {
    prefix: Env,
    native: [Handle; abi::MAX_RECORDS],
    class: u8,
    admitted_class: [u8; 241],
    admitted_methods: [[u8; 65]; abi::MAX_RECORDS],
    // Dedicated token addresses for each permitted frame call. Old local
    // witnesses cannot alias a subsequent call's active tokens.
    strings: [u8; 10],
    object_classes: [u8; 10],
    length_methods: [u8; 10],
    call_index: usize,
    #[cfg(authored_assets)]
    bound_asset: u8,
    installed: bool,
    class_live: bool,
    ready: bool,
    active: bool,
    callbacks: u32,
}

#[repr(C)]
struct GuestVm {
    prefix: Vm,
    env: *mut Env,
    owner_tid: i32,
}

unsafe extern "system" fn get_env(vm: *mut Vm, env: *mut Handle, version: i32) -> i32 {
    if env.is_null() { return -1; }
    env.write(null_mut());
    if version != abi::VERSION { return -3; }
    let state = &*vm.cast::<GuestVm>();
    if state.owner_tid != gettid() { return -2; }
    env.write(state.env.cast());
    0
}

unsafe extern "system" fn guest_get_version(env: *mut Env) -> i32 {
    let state = &mut *env.cast::<GuestEnv>();
    if state.installed { return abi::VERSION; }
    if !state.active || !emit(b"GET_VERSION\n") { return -1; }
    state.callbacks += 1;
    decimal().unwrap_or(-1)
}

unsafe extern "system" fn find_class(env: *mut Env, name: *const c_char) -> Handle {
    let state = &mut *env.cast::<GuestEnv>();
    if state.ready || state.active || !matches_name(name, &state.admitted_class) { return null_mut(); }
    ptr::addr_of_mut!(state.class).cast()
}

unsafe extern "system" fn register(
    env: *mut Env, class: Handle, methods: *const NativeMethod, count: i32,
) -> i32 {
    let state = &mut *env.cast::<GuestEnv>();
    if state.active || state.native.iter().any(|p| !p.is_null()) || class != ptr::addr_of_mut!(state.class).cast() {
        return -1;
    }
    let expected = state.admitted_methods.iter().filter(|name| name[0] != b'-').count();
    if methods.is_null() || count != expected as i32 || expected == 0 { return -1; }
    let mut accepted: [Handle; abi::MAX_RECORDS] = [null_mut(); abi::MAX_RECORDS];
    for index in 0..expected {
        let method = &*methods.add(index);
        let Some(slot) = abi::DESCRIPTORS.iter().position(|sig| equals(method.signature, sig)) else { return -1; };
        if state.admitted_methods[slot][0] == b'-' || !accepted[slot].is_null()
            || !matches_name(method.name, &state.admitted_methods[slot]) || method.function.is_null() {
            return -1;
        }
        accepted[slot] = method.function;
    }
    if !emit(b"GUEST_REGISTER\n") || decimal() != Some(1) { return -1; }
    // Commit only after the full declaration set has been validated and acknowledged.
    state.native = accepted;
    0
}

unsafe extern "system" fn get_object_class(env: *mut Env, object: Handle) -> Handle {
    let state = &mut *env.cast::<GuestEnv>();
    if !state.active || state.class_live || object != ptr::addr_of_mut!(state.strings[state.call_index]).cast()
        || !emit(b"GET_OBJECT_CLASS\n") || decimal() != Some(1)
    { return null_mut(); }
    state.class_live = true;
    ptr::addr_of_mut!(state.object_classes[state.call_index]).cast()
}

unsafe extern "system" fn get_method(
    env: *mut Env, class: Handle, name: *const c_char, signature: *const c_char,
) -> Handle {
    let state = &mut *env.cast::<GuestEnv>();
    if !state.active || !state.class_live || class != ptr::addr_of_mut!(state.object_classes[state.call_index]).cast()
        || !equals(name, abi::LENGTH_NAME) || !equals(signature, abi::LENGTH_SIG)
        || !emit(b"GET_METHOD_ID length ()I\n") || decimal() != Some(1)
    { return null_mut(); }
    ptr::addr_of_mut!(state.length_methods[state.call_index]).cast()
}

unsafe extern "system" fn call_int(env: *mut Env, object: Handle, method: Handle, args: *const c_void) -> i32 {
    let state = &mut *env.cast::<GuestEnv>();
    if !state.active || !state.class_live || !args.is_null() || object != ptr::addr_of_mut!(state.strings[state.call_index]).cast()
        || method != ptr::addr_of_mut!(state.length_methods[state.call_index]).cast() || !emit(b"CALL_INT_METHOD_A\n")
    { return -1; }
    decimal().unwrap_or(-1)
}

unsafe extern "system" fn delete_local(env: *mut Env, object: Handle) {
    let state = &mut *env.cast::<GuestEnv>();
    if state.active && object == ptr::addr_of_mut!(state.object_classes[state.call_index]).cast() {
        state.class_live = false;
    }
}

fn integer(bytes: &[u8]) -> Option<i32> {
    core::str::from_utf8(bytes).ok()?.parse().ok()
}

fn emit_scalar(value: i32) -> bool {
    let mut digits = [0u8; 12];
    let mut pos = digits.len() - 1;
    digits[pos] = b'\n';
    let mut magnitude = value.unsigned_abs();
    loop {
        pos -= 1;
        digits[pos] = b'0' + (magnitude % 10) as u8;
        magnitude /= 10;
        if magnitude == 0 { break; }
    }
    if value < 0 { pos -= 1; digits[pos] = b'-'; }
    emit(b"SCALAR_RESULT ") && emit(&digits[pos..])
}

fn dispatch_scalar(env: *mut Env, rest: &[u8]) -> Option<()> {
    let mut parts = rest.split(|&b| b == b' ');
    let slot = usize::try_from(integer(parts.next()?)?).ok()?;
    let value = integer(parts.next()?)?;
    if parts.next().is_some() || !(1..abi::MAX_RECORDS).contains(&slot)
        || (slot != 2 && value != 0) { return None; }
    let (function, class) = unsafe {
        let state = &mut *env.cast::<GuestEnv>();
        (state.native[slot], ptr::addr_of_mut!(state.class).cast())
    };
    if function.is_null() { return None; }
    // Scalar functions have no string reference. Guest JNI object
    // operations remain unavailable during these typed calls.
    let result = unsafe {
        match slot {
            1 => core::mem::transmute::<Handle, abi::NoArgIntFn>(function)(env, class),
            2 => core::mem::transmute::<Handle, abi::IntFn>(function)(env, class, value),
            3 => { core::mem::transmute::<Handle, abi::NoArgVoidFn>(function)(env, class); 0 },
            _ => return None,
        }
    };
    emit_scalar(result).then_some(())
}

fn scalar_until_bridge(env: *mut Env) -> Option<i32> {
    for _ in 0..64 {
        let mut line = [0u8; 64];
        let len = read_name(&mut line)?;
        let line = &line[..len];
        let Some(rest) = line.strip_prefix(b"S ") else { return integer(line); };
        dispatch_scalar(env, rest)?;
    }
    None
}

/// External app owns its native call ordering. There are no fixture event
/// tickets, fixed expected return values or invented graphics operations.
fn installed_scalar_session(env: *mut Env) -> Option<()> {
    let mut calls = 0;
    loop {
        let mut line = [0u8; 64];
        let len = read_name(&mut line)?;
        let line = &line[..len];
        if line == b"END" {
            return (calls > 0 && emit(b"INSTALLED_END\n")).then_some(());
        }
        if calls == 128 { return None; }
        dispatch_scalar(env, line.strip_prefix(b"S ")?)?;
        calls += 1;
    }
}

mod general_guest;

#[no_mangle]
pub extern "C" fn ddb_fixture_main(_: i32, _: Handle, _: Handle) -> i32 {
    let mode = decimal();
    if matches!(mode, Some(4) | Some(5) | Some(6) | Some(7) | Some(8) | Some(9) | Some(10) | Some(11) | Some(12) | Some(13)) { return general_guest::run(matches!(mode, Some(5)|Some(9)|Some(10)|Some(11)|Some(13)), matches!(mode, Some(6)|Some(9)|Some(11)|Some(13)), matches!(mode, Some(7)|Some(9)|Some(11)|Some(13)), mode == Some(8), matches!(mode, Some(10)|Some(11)|Some(13)), matches!(mode, Some(12)|Some(13))); }
    #[cfg(authored_interaction)]
    const CALLS: usize = 10;
    #[cfg(not(authored_interaction))]
    const CALLS: usize = 1;
    let functions = Native {
        reserved: [null_mut(); 4], get_version: Some(guest_get_version), slot5: null_mut(),
        find_class: Some(find_class), slots7_20: [null_mut(); 14], new_global_ref: None, delete_global_ref: None, delete_local_ref: Some(delete_local),
        is_same_object: None, slots25_30: [null_mut(); 6], get_object_class: Some(get_object_class), is_instance_of: None,
        get_method_id: Some(get_method), slots34_35: [null_mut(); 2], call_object_method_a: None,
        slots37_50: [null_mut(); 14], call_int_method_a: Some(call_int),
        slots52_53: [null_mut(); 2], call_long_method_a: None, slots55_62: [null_mut(); 8], call_void_method_a: None, slots64_112: [null_mut(); 49], get_static_method_id: None, slots114_118: [null_mut(); 5], call_static_boolean_method_a: None, slots120_162: [null_mut(); 43], new_string: None, get_string_length: None, get_string_chars: None, release_string_chars: None, new_string_utf: None,
        get_string_utf_length: None, get_string_utf_chars: None, release_string_utf_chars: None,
        get_array_length: None, slot172: null_mut(), get_object_array_element: None, slots174_175: [null_mut(); 2], new_byte_array: None, slots177_178: [null_mut(); 2], new_int_array: None,
        slots180_199: [null_mut(); 20], get_byte_array_region: None, slots201_202: [null_mut(); 2],
        get_int_array_region: None, slots204_207: [null_mut(); 4], set_byte_array_region: None,
        slots209_210: [null_mut(); 2], set_int_array_region: None, slots212_214: [null_mut(); 3],
        register_natives: Some(register), unregister_natives: None, slots217_218: [null_mut(); 2], get_java_vm: None, slots220_227: [null_mut(); 8],
        exception_check: None,
    };
    let mut state = GuestEnv {
        prefix: Env { slots: &functions }, class: 0, admitted_class: [0; 241], admitted_methods: [[0; 65]; abi::MAX_RECORDS], strings: [0; 10], object_classes: [0; 10],
        length_methods: [0; 10], call_index: 0,
        #[cfg(authored_assets)]
        bound_asset: 0,
        installed: false, class_live: false, ready: false, native: [null_mut(); abi::MAX_RECORDS], active: false, callbacks: 0,
    };
    let env = ptr::addr_of_mut!(state.prefix);
    let invoke = Invoke { reserved: [null_mut(); 3], destroy_vm: None, attach_current_thread: None,
        detach_current_thread: None, get_env: Some(get_env), attach_current_thread_as_daemon: None };
    let mut vm = GuestVm { prefix: Vm { slots: &invoke }, env, owner_tid: unsafe { gettid() } };
    let (asset_mode, installed) = match mode {
        Some(1) => (false, false),
        Some(3) => (false, true),
        #[cfg(authored_assets)]
        Some(2) => (true, false),
        _ => return 9,
    };
    state.installed = installed;
    // Only the admitted, signature-verified developer module from trusted staging is mounted.
    let library = unsafe { dlopen(b"/fixture/libddb_admitted_module.so\0".as_ptr(), 2) };
    if library.is_null() { return 5; }
    let Some(class_len) = read_name(&mut state.admitted_class) else { return 11; };
    if !abi::valid_class(&state.admitted_class[..class_len]) { return 11; }
    for (slot, method) in state.admitted_methods.iter_mut().enumerate() {
        let Some(len) = read_name(method) else { return 11; };
        if !(abi::valid_identifier(&method[..len]) || ((slot != 0 || installed) && &method[..len] == b"-")) {
            return 11;
        }
    }
    if installed && (state.admitted_methods[0][0] != b'-' ||
        state.admitted_methods[1..].iter().all(|name| name[0] == b'-')) { return 11; }
    let symbol = unsafe { dlsym(library, b"JNI_OnLoad\0".as_ptr()) };
    if symbol.is_null() { return 6; }
    let on_load: OnLoadFn = unsafe { core::mem::transmute(symbol) };
    if unsafe { on_load(ptr::addr_of_mut!(vm.prefix), null_mut()) } != abi::VERSION { return 7; }
    state.ready = true;
    if installed {
        if !state.native[0].is_null() || state.native[1..].iter().all(|p| p.is_null()) { return 8; }
        return if emit(b"INSTALLED_READY\n") && installed_scalar_session(env).is_some() { 0 } else { 12 };
    }
    if state.native[0].is_null() { return 8; }
    let method: BridgeFn = unsafe { core::mem::transmute(state.native[0]) };
    if asset_mode {
        #[cfg(authored_assets)]
        if !unsafe { probe_bound_asset(library, env, ptr::addr_of_mut!(state.bound_asset).cast()) } {
            return 10;
        }
        #[cfg(not(authored_assets))]
        return 10;
    }
    for index in 0..CALLS {
        let Some(input) = scalar_until_bridge(env) else { return 2; };
        state.call_index = index;
        state.active = true;
        let result = unsafe {
            method(env, ptr::addr_of_mut!(state.class).cast(), input, ptr::addr_of_mut!(state.strings[state.call_index]).cast())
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
