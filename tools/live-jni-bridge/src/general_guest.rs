//! Installed developer-native worker: one real module, many admitted classes
//! and typed primitive methods. No app pointer is sent over the transport.
use super::{abi, Env, Handle, Native, NativeMethod, Vm, Invoke, OnLoadFn, emit, read_name, equals, dlopen, dlsym};
use abi::general::{self as g, Plan, MAX_CLASSES, MAX_METHODS, MAX_CALLS};
use core::{ffi::c_char, ptr::{self, null_mut}};

#[repr(C)]
struct State {
    prefix: Env,
    plan: Plan,
    native: [Handle; MAX_METHODS],
    class_tokens: [u8; MAX_CLASSES],
    startup_live: [bool; MAX_CLASSES],
    receiver_tokens: [u8; MAX_CALLS],
    local_class_tokens: [u8; MAX_CALLS],
    active_method: Option<usize>,
    call: usize,
    class_live: bool,
    ready: bool,
    failed: bool,
}

#[repr(C)]
struct GeneralVm { prefix: Vm, env: *mut Env }

unsafe extern "system" fn get_env(vm: *mut Vm, out: *mut Handle, version: i32) -> i32 {
    if out.is_null() || version != abi::VERSION { return -3; }
    out.write((*vm.cast::<GeneralVm>()).env.cast());
    0
}

unsafe extern "system" fn get_version(_: *mut Env) -> i32 { abi::VERSION }

unsafe extern "system" fn find_class(env: *mut Env, name: *const c_char) -> Handle {
    let state = &mut *env.cast::<State>();
    if state.ready { state.failed = true; return null_mut(); }
    for owner in 0..state.plan.class_count {
        let class = &state.plan.classes[owner];
        if equals(name, &class.name[..=class.len]) && !state.startup_live[owner] {
            state.startup_live[owner] = true;
            return ptr::addr_of_mut!(state.class_tokens[owner]).cast();
        }
    }
    // No fabricated class references or ignored unsupported lookups.
    state.failed = true;
    null_mut()
}

unsafe fn class_owner(state: &mut State, class: Handle) -> Option<usize> {
    (0..state.plan.class_count).find(|&owner| state.startup_live[owner]
        && ptr::addr_of_mut!(state.class_tokens[owner]).cast() == class)
}

unsafe fn try_register(state: &mut State, class: Handle, methods: *const NativeMethod, count: i32) -> Option<()> {
    if state.ready || state.failed || methods.is_null() || count <= 0 || count as usize > state.plan.method_count {
        return None;
    }
    let owner = class_owner(state, class)?;
    let mut candidate = state.native;
    for n in 0..count as usize {
        let native = &*methods.add(n);
        if native.function.is_null() { return None; }
        let id = (0..state.plan.method_count).find(|&i| {
            let entry = &state.plan.methods[i];
            entry.owner == owner && equals(native.name, &entry.name[..=entry.len])
                && equals(native.signature, g::SIGNATURES[entry.signature])
        })?;
        if !candidate[id].is_null() { return None; }
        candidate[id] = native.function;
    }
    state.native = candidate;
    Some(())
}

unsafe extern "system" fn register(
    env: *mut Env, class: Handle, methods: *const NativeMethod, count: i32,
) -> i32 {
    let state = &mut *env.cast::<State>();
    if try_register(state, class, methods, count).is_some() { 0 }
    else { state.failed = true; -1 }
}

unsafe extern "system" fn object_class(env: *mut Env, object: Handle) -> Handle {
    let state = &mut *env.cast::<State>();
    let Some(method) = state.active_method else { state.failed = true; return null_mut(); };
    if state.plan.methods[method].is_static || state.class_live
        || object != ptr::addr_of_mut!(state.receiver_tokens[state.call]).cast() {
        state.failed = true;
        return null_mut();
    }
    // The supervisor only dispatches once the real HotSpot receiver's exact
    // class has been checked. This local token represents that class, not a
    // native address of any JVM object.
    state.class_live = true;
    ptr::addr_of_mut!(state.local_class_tokens[state.call]).cast()
}

unsafe extern "system" fn delete_local(env: *mut Env, reference: Handle) {
    let state = &mut *env.cast::<State>();
    if !state.ready {
        if let Some(owner) = class_owner(state, reference) { state.startup_live[owner] = false; }
        else { state.failed = true; }
    } else if state.active_method.is_some() && state.class_live
        && reference == ptr::addr_of_mut!(state.local_class_tokens[state.call]).cast() {
        state.class_live = false;
    } else { state.failed = true; }
}

fn write_result(value: i64) -> bool {
    let mut digits = [0u8; 21];
    let mut pos = 20;
    digits[pos] = b'\n';
    let mut magnitude = value.unsigned_abs();
    loop {
        pos -= 1;
        digits[pos] = b'0' + (magnitude % 10) as u8;
        magnitude /= 10;
        if magnitude == 0 { break; }
    }
    if value < 0 { pos -= 1; digits[pos] = b'-'; }
    emit(b"GENERAL_RESULT ") && emit(&digits[pos..])
}

/// The type of every invocation is selected from the same validated
/// descriptor as registration and comes from the actual ARM64 callback.
unsafe fn call(function: Handle, env: *mut Env, receiver: Handle, signature: usize, value: i64) -> Option<i64> {
    macro_rules! dispatch {
        ($($types:ty),* ; $($args:expr),*) => {{
            match signature % 4 {
                0 => { core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle $(, $types)*)>(function)(env, receiver $(, $args)*); 0 },
                1 => i64::from(core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle $(, $types)*) -> i32>(function)(env, receiver $(, $args)*)),
                2 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle $(, $types)*) -> i64>(function)(env, receiver $(, $args)*),
                3 => i64::from(core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle $(, $types)*) -> u8>(function)(env, receiver $(, $args)*)),
                _ => return None,
            }
        }};
    }
    Some(match signature / 4 {
        0 => dispatch!(;),
        1 => dispatch!(i32; value as i32),
        2 => dispatch!(i64; value),
        3 => dispatch!(u8; value as u8),
        _ => return None,
    })
}

fn calls(env: *mut Env) -> Option<()> {
    let mut call_index = 0;
    loop {
        let mut buf = [0u8; 80];
        let len = read_name(&mut buf)?;
        let line = &buf[..len];
        if line == b"END" { return (call_index > 0 && emit(b"GENERAL_END\n")).then_some(()); }
        if call_index == MAX_CALLS { return None; }
        let mut fields = line.split(|&b| b == b' ');
        if fields.next()? != b"C" { return None; }
        let id = g::index(fields.next()?)?;
        let input = g::integer(fields.next()?)?;
        if fields.next().is_some() { return None; }
        let (function, receiver, signature) = unsafe {
            let state = &mut *env.cast::<State>();
            if id >= state.plan.method_count || state.native[id].is_null() || state.failed { return None; }
            let method = state.plan.methods[id];
            if !g::input_valid(method.signature, input) { return None; }
            state.call = call_index;
            state.active_method = Some(id);
            let receiver = if method.is_static { ptr::addr_of_mut!(state.class_tokens[method.owner]).cast() }
                else { ptr::addr_of_mut!(state.receiver_tokens[call_index]).cast() };
            (state.native[id], receiver, method.signature)
        };
        let result = unsafe { call(function, env, receiver, signature, input)? };
        unsafe {
            let state = &mut *env.cast::<State>();
            state.active_method = None;
            // Local guest class handles expire at every native return.
            state.class_live = false;
            if state.failed || !g::result_valid(signature, result) { return None; }
        }
        if !write_result(result) { return None; }
        call_index += 1;
    }
}

pub(super) fn run() -> i32 {
    let Some(plan) = Plan::read(read_name) else { return 20; };
    let functions = Native {
        reserved: [null_mut(); 4], get_version: Some(get_version), slot5: null_mut(),
        find_class: Some(find_class), slots7_20: [null_mut(); 14], new_global_ref: None,
        delete_global_ref: None, delete_local_ref: Some(delete_local), is_same_object: None,
        slots25_30: [null_mut(); 6], get_object_class: Some(object_class), is_instance_of: None,
        get_method_id: None, slots34_35: [null_mut(); 2], call_object_method_a: None,
        slots37_50: [null_mut(); 14], call_int_method_a: None, slots52_112: [null_mut(); 61],
        get_static_method_id: None, slots114_167: [null_mut(); 54],
        get_string_utf_length: None, get_string_utf_chars: None, release_string_utf_chars: None,
        get_array_length: None, slot172: null_mut(), get_object_array_element: None, slots174_214: [null_mut(); 41],
        register_natives: Some(register), unregister_natives: None, slots217_227: [null_mut(); 11],
        exception_check: None,
    };
    let mut state = State { prefix: Env { slots: &functions }, plan, native: [null_mut(); MAX_METHODS],
        class_tokens: [0; MAX_CLASSES], startup_live: [false; MAX_CLASSES], receiver_tokens: [0; MAX_CALLS],
        local_class_tokens: [0; MAX_CALLS], active_method: None, call: 0, class_live: false,
        ready: false, failed: false };
    let env = ptr::addr_of_mut!(state.prefix);
    let invoke = Invoke { unused: [null_mut(); 6], get_env: Some(get_env) };
    let mut vm = GeneralVm { prefix: Vm { slots: &invoke }, env };
    // This same fixed path is staged by the existing signed exact graph gate.
    let library = unsafe { dlopen(b"/fixture/libddb_admitted_module.so\0".as_ptr(), 2) };
    if library.is_null() { return 21; }
    let symbol = unsafe { dlsym(library, b"JNI_OnLoad\0".as_ptr()) };
    if symbol.is_null() { return 22; }
    let on_load: OnLoadFn = unsafe { core::mem::transmute(symbol) };
    if unsafe { on_load(ptr::addr_of_mut!(vm.prefix), null_mut()) } != abi::VERSION
        || state.failed || state.native[..state.plan.method_count].iter().any(|p| p.is_null()) {
        return 23;
    }
    state.ready = true;
    state.startup_live.fill(false);
    let mut ack = [0u8; 16];
    if !emit(b"GENERAL_READY\n") || read_name(&mut ack) != Some(5) || &ack[..5] != b"START" { return 24; }
    if calls(env).is_some() { 0 } else { 25 }
}
