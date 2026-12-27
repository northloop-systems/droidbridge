//! Installed developer-native worker: one real module, many admitted classes
//! and typed primitive methods. No app pointer is sent over the transport.
use super::{abi, Env, Handle, Native, NativeMethod, Vm, Invoke, OnLoadFn, emit, read_name, equals, dlopen, dlsym};
use abi::general::{self as g, Plan, MAX_CLASSES, MAX_METHODS, MAX_CALLS};
use core::{ffi::c_char, ptr::{self, null_mut}};

mod arrays;
mod object_arrays;
mod threads;
mod strings;
mod callbacks;
mod context;

// Never reissue a deleted class-token address in the same or a later call.
const MULTI_CLASS_GENERATIONS: usize = 4;

#[repr(C)]
struct State {
    prefix: Env,
    plan: Plan,
    native: [Handle; MAX_METHODS],
    class_tokens: [u8; MAX_CLASSES],
    startup_live: [bool; MAX_CLASSES],
    receiver_tokens: [u8; MAX_CALLS],
    argument_tokens: [u8; MAX_CALLS],
    argument_class_tokens: [u8; MAX_CALLS],
    multi_tokens: [[u8; 3]; MAX_CALLS],
    multi_class_tokens: [[[u8; MULTI_CLASS_GENERATIONS]; 3]; MAX_CALLS],
    multi_live: [bool; 3],
    multi_class_live: [[bool; MULTI_CLASS_GENERATIONS]; 3],
    multi_class_next: [usize; 3],
    local_class_tokens: [u8; MAX_CALLS],
    active_method: Option<usize>,
    call: usize,
    class_live: bool,
    argument_class_live: bool,
    receiver_live: bool,
    argument_live: bool,
    packet: g::Call,
    utf16: [u16; g::MAX_UTF16],
    utf8: [u8; g::MAX_UTF8 + 1],
    chars_borrowed: bool,
    utf_borrowed: bool,
    arrays: arrays::Arrays,
    object_arrays: object_arrays::Objects,
    strings: strings::Strings,
    second: strings::SecondInput,
    callbacks: callbacks::Callbacks,
    context: context::ContextState,
    ready: bool,
    failed: bool,
}

#[repr(C)]
struct GeneralVm { prefix: Vm, env: *mut Env }

unsafe fn owner_state<'a>(env: *mut Env) -> Option<&'a mut State> {
    threads::owner_env(env).then(|| &mut *env.cast::<State>())
}

unsafe extern "system" fn get_version(env: *mut Env) -> i32 {
    if threads::owner_env(env) { abi::VERSION } else { -1 }
}

unsafe extern "system" fn find_class(env: *mut Env, name: *const c_char) -> Handle {
    let Some(state) = owner_state(env) else { return null_mut(); };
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
            let mut descriptor = [0; g::MAX_DESCRIPTOR];
            entry.owner == owner && equals(native.name, &entry.name[..=entry.len])
                && entry.descriptor(&state.plan, &mut descriptor).is_some_and(|d| equals(native.signature, d))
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
    let Some(state) = owner_state(env) else { return -1; };
    if try_register(state, class, methods, count).is_some() { 0 }
    else { state.failed = true; -1 }
}

/// Class identity is grounded by the host's exact class checks, never by
/// an address from the JVM. Instance and argument local tokens are separate
/// even when they denote the same real Java object.
unsafe fn identity(state: &mut State, reference: Handle) -> Option<(u8, usize)> {
    if reference.is_null() { return Some((0, 0)); }
    if !state.ready { return class_owner(state, reference).map(|owner| (2, owner)); }
    let method = state.plan.methods[state.active_method?];
    if let Some(identity) = state.object_arrays.identity(state.call, reference) { return Some(identity); }
    if state.receiver_live && reference == ptr::addr_of_mut!(state.receiver_tokens[state.call]).cast() {
        return Some(if method.is_static { (2, method.owner) } else { (1, 0) });
    }
    for i in 0..g::multi_arity(method.signature) {
        if state.multi_live[i] && reference == ptr::addr_of_mut!(state.multi_tokens[state.call][i]).cast() {
            return Some((1, state.packet.args[i] as usize));
        }
        for generation in 0..state.multi_class_next[i] {
            if state.multi_class_live[i][generation]
                && reference == ptr::addr_of_mut!(state.multi_class_tokens[state.call][i][generation]).cast() {
                return Some((2, if method.argument_class(i) == g::STRING_CLASS { g::NO_OWNER } else { method.argument_class(i) }));
            }
        }
    }
    if state.argument_live && reference == ptr::addr_of_mut!(state.argument_tokens[state.call]).cast() {
        return Some((1, if state.packet.alias { 0 } else { 1 }));
    }
    if state.second.live && reference == ptr::addr_of_mut!(state.second.token[state.call]).cast() {
        return Some((1, if state.second.header.alias { 1 } else { 4 }));
    }
    if state.second.class_live && reference == ptr::addr_of_mut!(state.second.class_token[state.call]).cast() {
        return Some((2, g::NO_OWNER));
    }
    if state.class_live && reference == ptr::addr_of_mut!(state.local_class_tokens[state.call]).cast() {
        return Some((2, method.owner));
    }
    if state.strings.live && reference == ptr::addr_of_mut!(state.strings.token[state.call]).cast() {
        return Some((1, 3));
    }
    if state.strings.class_live && reference == ptr::addr_of_mut!(state.strings.class_token[state.call]).cast() {
        return Some((2, g::NO_OWNER));
    }
    if state.arrays.live && reference == ptr::addr_of_mut!(state.arrays.output_token[state.call]).cast() {
        return Some((1, 2));
    }
    if state.arrays.class_live && reference == ptr::addr_of_mut!(state.arrays.output_class_token[state.call]).cast() {
        return Some((2, g::NO_OWNER + if state.arrays.output_kind == g::REF_BYTE_ARRAY { 2 } else { 3 }));
    }
    if state.context.live && reference==state.context.manager(state.call) {
        return Some((1,5));
    }
    if state.argument_class_live && reference == ptr::addr_of_mut!(state.argument_class_tokens[state.call]).cast() {
        return Some((2, match state.packet.kind {
            g::REF_STRING => g::NO_OWNER,
            g::REF_SURFACE => g::NO_OWNER + 1,
            g::REF_BYTE_ARRAY => g::NO_OWNER + 2,
            g::REF_INT_ARRAY => g::NO_OWNER + 3,
            g::REF_ASSET => g::NO_OWNER + 4,
            g::REF_CONTEXT => if state.packet.owner==g::NO_OWNER {g::NO_OWNER+5} else {state.packet.owner},
            _ => state.packet.owner,
        }));
    }
    None
}

unsafe extern "system" fn same_object(env: *mut Env, a: Handle, b: Handle) -> u8 {
    let Some(state) = owner_state(env) else { return 0; };
    match (identity(state, a), identity(state, b)) {
        (Some(a), Some(b)) => u8::from(a == b),
        _ => {
            if state.active_method.is_some_and(|id| g::object_array_signature(state.plan.methods[id].signature)) {
                let message=b"DDB JNI object array local identity refused: stale or deleted reference\n";
                unsafe { super::write(2,message.as_ptr(),message.len()); }
            }
            state.failed = true; 0
        },
    }
}

unsafe extern "system" fn object_class(env: *mut Env, object: Handle) -> Handle {
    let Some(state) = owner_state(env) else { return null_mut(); };
    let Some(method) = state.active_method else { state.failed = true; return null_mut(); };
    if let Some(class) = object_arrays::class(state, object) { return class; }
    if !state.plan.methods[method].is_static && state.receiver_live && !state.class_live
        && object == ptr::addr_of_mut!(state.receiver_tokens[state.call]).cast() {
        state.class_live = true;
        return ptr::addr_of_mut!(state.local_class_tokens[state.call]).cast();
    }
    for i in 0..g::multi_arity(state.plan.methods[method].signature) {
        if state.multi_live[i] && object == ptr::addr_of_mut!(state.multi_tokens[state.call][i]).cast() {
            let generation = state.multi_class_next[i];
            if generation == MULTI_CLASS_GENERATIONS { break; }
            state.multi_class_next[i] += 1;
            state.multi_class_live[i][generation] = true;
            return ptr::addr_of_mut!(state.multi_class_tokens[state.call][i][generation]).cast();
        }
    }
    if state.second.live && !state.second.class_live
        && object == ptr::addr_of_mut!(state.second.token[state.call]).cast() {
        state.second.class_live = true;
        return ptr::addr_of_mut!(state.second.class_token[state.call]).cast();
    }
    if state.strings.live && !state.strings.class_live
        && object == ptr::addr_of_mut!(state.strings.token[state.call]).cast() {
        state.strings.class_live = true;
        return ptr::addr_of_mut!(state.strings.class_token[state.call]).cast();
    }
    if state.arrays.live && !state.arrays.class_live
        && object == ptr::addr_of_mut!(state.arrays.output_token[state.call]).cast() {
        state.arrays.class_live = true;
        return ptr::addr_of_mut!(state.arrays.output_class_token[state.call]).cast();
    }
    if state.argument_live && !state.argument_class_live
        && object == ptr::addr_of_mut!(state.argument_tokens[state.call]).cast() {
        if state.packet.kind==g::REF_CONTEXT {
            if state.context.class_issued {state.failed=true;return null_mut();}
            state.context.class_issued=true;
        }
        state.argument_class_live = true;
        return ptr::addr_of_mut!(state.argument_class_tokens[state.call]).cast();
    }
    state.failed = true;
    null_mut()
}

unsafe extern "system" fn delete_local(env: *mut Env, reference: Handle) {
    let Some(state) = owner_state(env) else { return; };
    if reference.is_null() { return; }
    if !state.ready {
        if let Some(owner) = class_owner(state, reference) { state.startup_live[owner] = false; }
        else { state.failed = true; }
        return;
    }
    if let Some(method) = state.active_method {
        if state.object_arrays.delete(state.call, reference) { return; }
        if context::delete(env,state,reference) {return;}
        for i in 0..g::multi_arity(state.plan.methods[method].signature) {
            if state.multi_live[i] && reference == ptr::addr_of_mut!(state.multi_tokens[state.call][i]).cast() {
                if state.plan.methods[method].argument_class(i) == g::STRING_CLASS
                    && (state.chars_borrowed || state.utf_borrowed) { state.failed = true; return; }
                state.multi_live[i] = false; return;
            }
            for generation in 0..state.multi_class_next[i] {
                if state.multi_class_live[i][generation]
                    && reference == ptr::addr_of_mut!(state.multi_class_tokens[state.call][i][generation]).cast() {
                    state.multi_class_live[i][generation] = false; return;
                }
            }
        }
        if state.class_live && reference == ptr::addr_of_mut!(state.local_class_tokens[state.call]).cast() {
            state.class_live = false; return;
        }
        if state.second.class_live && reference == ptr::addr_of_mut!(state.second.class_token[state.call]).cast() {
            state.second.class_live = false; return;
        }
        if state.second.live && reference == ptr::addr_of_mut!(state.second.token[state.call]).cast()
            && !state.second.chars_borrowed && !state.second.utf_borrowed {
            state.second.live = false; return;
        }
        if state.strings.class_live && reference == ptr::addr_of_mut!(state.strings.class_token[state.call]).cast() {
            state.strings.class_live = false; return;
        }
        if state.strings.live && reference == ptr::addr_of_mut!(state.strings.token[state.call]).cast()
            && !state.strings.chars_borrowed && !state.strings.utf_borrowed {
            state.strings.live = false; return;
        }
        if state.arrays.class_live && reference == ptr::addr_of_mut!(state.arrays.output_class_token[state.call]).cast() {
            state.arrays.class_live = false; return;
        }
        if state.arrays.live && reference == ptr::addr_of_mut!(state.arrays.output_token[state.call]).cast() {
            state.arrays.live = false; return;
        }
        if state.argument_class_live && reference == ptr::addr_of_mut!(state.argument_class_tokens[state.call]).cast() {
            state.argument_class_live = false; return;
        }
        if state.receiver_live && reference == ptr::addr_of_mut!(state.receiver_tokens[state.call]).cast() {
            state.receiver_live = false; return;
        }
        if state.argument_live && reference == ptr::addr_of_mut!(state.argument_tokens[state.call]).cast()
            && !state.chars_borrowed && !state.utf_borrowed {
            state.argument_live = false; return;
        }
    }
    state.failed = true;
}

#[derive(Clone, Copy)]
enum StringLocation { First, Second, Created }
/// A stale/foreign/null token is a fatal refusal.
unsafe fn string_location(state: &mut State, string: Handle) -> Option<StringLocation> {
    if let Some(method) = state.active_method {
        if let Some(i) = state.plan.methods[method].string_argument() {
            if state.multi_live[i] && string == ptr::addr_of_mut!(state.multi_tokens[state.call][i]).cast() {
                return Some(StringLocation::First);
            }
        }
        if state.packet.kind == g::REF_STRING && state.argument_live
            && string == ptr::addr_of_mut!(state.argument_tokens[state.call]).cast() { return Some(StringLocation::First); }
        if state.second.live && string == ptr::addr_of_mut!(state.second.token[state.call]).cast() { return Some(StringLocation::Second); }
        if state.strings.live && string == ptr::addr_of_mut!(state.strings.token[state.call]).cast() { return Some(StringLocation::Created); }
    }
    unsafe { super::write(2, b"DDB JNI String argument refused: stale or wrong local reference\n".as_ptr(), b"DDB JNI String argument refused: stale or wrong local reference\n".len()); }
    state.failed = true;
    None
}

unsafe extern "system" fn string_length(env: *mut Env, string: Handle) -> i32 {
    let Some(state) = owner_state(env) else { return -1; };
    match string_location(state, string) {
        Some(StringLocation::First) => state.packet.utf16 as i32, Some(StringLocation::Second) => state.second.header.utf16 as i32, Some(StringLocation::Created) => state.strings.unit_len as i32, None => -1,
    }
}
unsafe extern "system" fn string_utf_length(env: *mut Env, string: Handle) -> i32 {
    let Some(state) = owner_state(env) else { return -1; };
    match string_location(state, string) {
        Some(StringLocation::First) => state.packet.utf8 as i32, Some(StringLocation::Second) => state.second.header.utf8 as i32, Some(StringLocation::Created) => state.strings.byte_len as i32, None => -1,
    }
}
unsafe extern "system" fn string_chars(env: *mut Env, string: Handle, copy: *mut u8) -> *const u16 {
    let Some(state) = owner_state(env) else { return ptr::null(); };
    let (borrowed, chars) = match string_location(state, string) {
        Some(StringLocation::First) => (&mut state.chars_borrowed, state.utf16.as_ptr()),
        Some(StringLocation::Second) => (&mut state.second.chars_borrowed, state.second.units.as_ptr()),
        Some(StringLocation::Created) => (&mut state.strings.chars_borrowed, state.strings.units.as_ptr()),
        None => return ptr::null(),
    };
    if *borrowed { state.failed = true; return ptr::null(); }
    *borrowed = true;
    if !copy.is_null() { copy.write(1); }
    chars
}
unsafe extern "system" fn string_utf_chars(env: *mut Env, string: Handle, copy: *mut u8) -> *const c_char {
    let Some(state) = owner_state(env) else { return ptr::null(); };
    let (borrowed, chars) = match string_location(state, string) {
        Some(StringLocation::First) => (&mut state.utf_borrowed, state.utf8.as_ptr()),
        Some(StringLocation::Second) => (&mut state.second.utf_borrowed, state.second.bytes.as_ptr()),
        Some(StringLocation::Created) => (&mut state.strings.utf_borrowed, state.strings.bytes.as_ptr()),
        None => return ptr::null(),
    };
    if *borrowed { state.failed = true; return ptr::null(); }
    *borrowed = true;
    if !copy.is_null() { copy.write(1); }
    chars.cast()
}
unsafe extern "system" fn release_chars(env: *mut Env, string: Handle, chars: *const u16) {
    let Some(state) = owner_state(env) else { return; };
    let (borrowed, expected) = match string_location(state, string) {
        Some(StringLocation::First) => (&mut state.chars_borrowed, state.utf16.as_ptr()),
        Some(StringLocation::Second) => (&mut state.second.chars_borrowed, state.second.units.as_ptr()),
        Some(StringLocation::Created) => (&mut state.strings.chars_borrowed, state.strings.units.as_ptr()),
        None => return,
    };
    if !*borrowed || chars != expected { string_release_failure(state); return; }
    *borrowed = false;
}
unsafe extern "system" fn release_utf_chars(env: *mut Env, string: Handle, chars: *const c_char) {
    let Some(state) = owner_state(env) else { return; };
    let (borrowed, expected) = match string_location(state, string) {
        Some(StringLocation::First) => (&mut state.utf_borrowed, state.utf8.as_ptr()),
        Some(StringLocation::Second) => (&mut state.second.utf_borrowed, state.second.bytes.as_ptr()),
        Some(StringLocation::Created) => (&mut state.strings.utf_borrowed, state.strings.bytes.as_ptr()),
        None => return,
    };
    if !*borrowed || chars != expected.cast() { string_release_failure(state); return; }
    *borrowed = false;
}

fn string_release_failure(state: &mut State) {
    let message = b"DDB JNI String release refused: wrong reference or borrowed pointer\n";
    unsafe { super::write(2, message.as_ptr(), message.len()); }
    state.failed = true;
}

fn string_payload(units: &mut [u16; g::MAX_UTF16], bytes: &mut [u8; g::MAX_UTF8+1], unit_len: usize, byte_len: usize) -> Option<()> {
    let mut hex = [0u8; g::MAX_HEX + 1];
    let len = read_name(&mut hex)?;
    if len != unit_len * 4 { return None; }
    for (i, pair) in hex[..len].chunks_exact(4).enumerate() {
        units[i] = (u16::from(g::hex_byte(&pair[..2])?) << 8) | u16::from(g::hex_byte(&pair[2..])?);
    }
    let len = read_name(&mut hex)?;
    if len != byte_len * 2 { return None; }
    for (i, pair) in hex[..len].chunks_exact(2).enumerate() {
        bytes[i] = g::hex_byte(pair)?;
    }
    bytes[byte_len] = 0;
    g::representations_match(&units[..unit_len], &bytes[..byte_len]).then_some(())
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
unsafe fn call(function: Handle, env: *mut Env, receiver: Handle, signature: usize, packet: g::Call, reference: Handle, second: Handle, multi: [Handle; 3]) -> Option<i64> {
    let [value, b, c] = packet.args;
    if signature >= 16 {
        match signature {
            g::APP_REFS_2_VOID => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle, Handle)>(function)(env, receiver, multi[0], multi[1]),
            g::APP_REFS_2_BOOL => return Some(i64::from(core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle, Handle) -> u8>(function)(env, receiver, multi[0], multi[1]))),
            g::APP_REFS_3_VOID => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle, Handle, Handle)>(function)(env, receiver, multi[0], multi[1], multi[2]),
            g::APP_REFS_3_BOOL => return Some(i64::from(core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle, Handle, Handle) -> u8>(function)(env, receiver, multi[0], multi[1], multi[2]))),
            16 | 21 | g::APP_REF_VOID | g::OBJECT_ARRAY_VOID => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle)>(function)(env, receiver, reference),
            g::APP_REF_BOOL | g::OBJECT_ARRAY_BOOL => return Some(i64::from(core::mem::transmute::<Handle,
                unsafe extern "system" fn(*mut Env, Handle, Handle) -> u8>(function)(env, receiver, reference))),
            17 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i32, Handle, i64)>(function)(env, receiver, value as i32, reference, b),
            18 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i32, i32)>(function)(env, receiver, value as i32, b as i32),
            19 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i64, i64)>(function)(env, receiver, value, b),
            20 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i64, i64, u8)>(function)(env, receiver, value, b, c as u8),
            32 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i64, i64, i64, Handle)>(function)(env, receiver, value, b, c, reference),
            33 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i64, i64, Handle)>(function)(env, receiver, value, b, reference),
            34 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i32, Handle, Handle, i64)>(function)(env, receiver, value as i32, reference, second, b),
            35 | 36 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle)>(function)(env, receiver, reference),
            37 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i32, Handle)>(function)(env, receiver, packet.surface_int?, reference),
            38 => return Some(i64::from(core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i32, Handle) -> u8>(function)(env, receiver, packet.surface_int?, reference))),
            22 | 29 | g::CONTEXT_ASSETS => return Some(i64::from(core::mem::transmute::<Handle,
                unsafe extern "system" fn(*mut Env, Handle, Handle) -> i32>(function)(env, receiver, reference))),
            _ => return None,
        }
        return Some(0);
    }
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

/// Trusted NDK shim capability scoped to the exact current Java Surface
/// witness. The scope implementation owns the real guest-side backing.
struct SurfaceScope {
    begin: unsafe extern "C" fn(Handle, Handle, u32, i32, i32) -> i32,
    end: unsafe extern "C" fn(Handle, Handle) -> i32,
    finish: Option<unsafe extern "C" fn() -> i32>,
}

unsafe fn surface_scope(persistent: bool) -> Option<SurfaceScope> {
    let module = dlopen(b"/fixture/libandroid.so\0".as_ptr(), 2);
    if module.is_null() { return None; }
    let begin = dlsym(module, if persistent { b"ddb_surface_persistent_begin\0".as_ptr() } else { b"ddb_surface_scope_begin\0".as_ptr() });
    let end = dlsym(module, if persistent { b"ddb_surface_persistent_end\0".as_ptr() } else { b"ddb_surface_scope_end\0".as_ptr() });
    let finish = if persistent {
        let symbol = dlsym(module, b"ddb_surface_persistent_finish\0".as_ptr());
        if symbol.is_null() { return None; }
        Some(core::mem::transmute(symbol))
    } else { None };
    if begin.is_null() || end.is_null() { return None; }
    Some(SurfaceScope { begin: core::mem::transmute(begin), end: core::mem::transmute(end), finish })
}

#[derive(Clone, Copy)]
struct AssetScope {
    begin: unsafe extern "C" fn(Handle, Handle) -> i32,
    end: unsafe extern "C" fn(Handle, Handle) -> i32,
    finish: unsafe extern "C" fn() -> i32,
}

/// Start only the explicitly inherited authenticated native broker peer.
/// No manager is bound to the app before a checked Java argument arrives.
unsafe fn asset_scope() -> Option<AssetScope> {
    let module = dlopen(b"/fixture/libandroid.so\0".as_ptr(), 2);
    if module.is_null() { return None; }
    let start = dlsym(module, b"ddb_installed_asset_session_start\0".as_ptr());
    let begin = dlsym(module, b"ddb_installed_asset_scope_begin\0".as_ptr());
    let end = dlsym(module, b"ddb_installed_asset_scope_end\0".as_ptr());
    let finish = dlsym(module, b"ddb_installed_asset_session_end\0".as_ptr());
    if [start, begin, end, finish].iter().any(|p| p.is_null()) { return None; }
    let start: unsafe extern "C" fn() -> i32 = core::mem::transmute(start);
    if start() != 0 { return None; }
    Some(AssetScope { begin: core::mem::transmute(begin), end: core::mem::transmute(end), finish: core::mem::transmute(finish) })
}

type AudioFinish = unsafe extern "C" fn() -> i32;
unsafe fn audio_session() -> Option<AudioFinish> {
    let module = dlopen(b"/fixture/libOpenSLES.so\0".as_ptr(), 2);
    if module.is_null() { return None; }
    let start = dlsym(module, b"ddb_installed_audio_start\0".as_ptr());
    let finish = dlsym(module, b"ddb_installed_audio_finish\0".as_ptr());
    if start.is_null() || finish.is_null() { return None; }
    let start: unsafe extern "C" fn() -> i32 = core::mem::transmute(start);
    if start() != 0 { return None; }
    Some(core::mem::transmute(finish))
}

fn calls(env: *mut Env, scope: Option<&SurfaceScope>, assets: Option<&AssetScope>, audio: Option<AudioFinish>, thread_mode: bool) -> Option<()> {
    let mut call_index = 0;
    let mut asset_calls = 0;
    loop {
        let mut buf = [0u8; 192];
        let len = read_name(&mut buf)?;
        let line = &buf[..len];
        if line == b"END" {
            if let Some(finish) = scope.and_then(|s| s.finish) {
                if unsafe { finish() } != 0 { return None; }
            }
            if threads::failed() || (thread_mode && threads::completed() == 0) { return None; }
            if let Some(assets) = assets {
                if asset_calls == 0 || unsafe { (assets.finish)() } != 0 { return None; }
                if !emit(b"ASSET_END_ACK\n") { return None; }
            }
            if let Some(finish) = audio {
                if unsafe { finish() } != 0 || !emit(b"AUDIO_END_ACK\n") { return None; }
            }
            return (call_index > 0 && emit(b"GENERAL_END\n")).then_some(());
        }
        if call_index == MAX_CALLS { return None; }
        let mut fields = line.split(|&b| b == b' ');
        if fields.next()? != b"C" { return None; }
        let id = g::index(fields.next()?)?;
        let packet = g::Call::parse(fields)?;
        let (function, receiver, signature, reference, second, multi) = unsafe {
            let state = &mut *env.cast::<State>();
            if id >= state.plan.method_count || state.native[id].is_null() || state.failed { return None; }
            let method = state.plan.methods[id];
            if !method.valid_packet(packet, state.plan.class_count) { return None; }
            state.packet = packet;
            if packet.kind == g::REF_STRING || method.string_payload(packet) { string_payload(&mut state.utf16, &mut state.utf8, packet.utf16, packet.utf8)?; }
            if method.signature == 34 {
                let mut line = [0u8; 80];
                let len = read_name(&mut line)?;
                let fields = line[..len].strip_prefix(b"SECOND_STRING ")?;
                let header = g::SecondString::parse(fields.split(|&b| b == b' '))?;
                if !header.valid(packet) { return None; }
                state.second.header = header;
                state.second.live = header.kind == g::REF_STRING;
                if state.second.live {
                    string_payload(&mut state.second.units, &mut state.second.bytes, header.utf16, header.utf8)?;
                    if header.alias && (state.second.units[..header.utf16] != state.utf16[..packet.utf16]
                        || state.second.bytes[..header.utf8] != state.utf8[..packet.utf8]) { return None; }
                }
            }
            if matches!(packet.kind, g::REF_BYTE_ARRAY | g::REF_INT_ARRAY) { arrays::read_input(state)?; }
            if packet.kind == g::REF_OBJECT_ARRAY { object_arrays::read_input(state, &method)?; }
            state.call = call_index;
            state.active_method = Some(id);
            state.receiver_live = true;
            state.argument_live = matches!(packet.kind, g::REF_STRING | g::REF_OBJECT | g::REF_SURFACE | g::REF_BYTE_ARRAY | g::REF_INT_ARRAY | g::REF_ASSET | g::REF_CONTEXT | g::REF_OBJECT_ARRAY);
            let receiver = ptr::addr_of_mut!(state.receiver_tokens[call_index]).cast();
            let reference = if state.argument_live { ptr::addr_of_mut!(state.argument_tokens[call_index]).cast() }
                else { null_mut() };
            let second = if state.second.live { ptr::addr_of_mut!(state.second.token[call_index]).cast() }
                else { null_mut() };
            let mut multi = [null_mut(); 3];
            for (i, token) in multi.iter_mut().enumerate().take(g::multi_arity(method.signature)) {
                if packet.args[i] >= 0 {
                    state.multi_live[i] = true;
                    *token = ptr::addr_of_mut!(state.multi_tokens[call_index][i]).cast();
                }
            }
            (state.native[id], receiver, method.signature, reference, second, multi)
        };
        if !threads::begin_call(signature) { return None; }
        if matches!(signature, 30 | 31) {
            let result = unsafe {
                match signature {
                    30 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle) -> Handle>(function)(env, receiver),
                    31 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle) -> Handle>(function)(env, receiver, reference),
                    _ => return None,
                }
            };
            if !threads::finish_call() { return None; }
            unsafe { strings::receipt(&mut *env.cast::<State>(), result, signature)?; }
            let state = unsafe { &mut *env.cast::<State>() };
            state.active_method = None; state.receiver_live = false; state.argument_live = false;
            state.class_live = false; state.argument_class_live = false;
            state.utf16.fill(0); state.utf8.fill(0); state.strings.reset();
            call_index += 1;
            continue;
        }
        if g::array_signature(signature).is_some() {
            let result = unsafe {
                match signature {
                    23 | 24 => {
                        core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle)>(function)(env, receiver, reference);
                        null_mut()
                    },
                    25 | 26 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle) -> Handle>(function)(env, receiver),
                    27 | 28 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle) -> Handle>(function)(env, receiver, reference),
                    _ => return None,
                }
            };
            // Receipt validates the actual returned local token before expiry.
            if !threads::finish_call() { return None; }
            unsafe { arrays::receipt(&mut *env.cast::<State>(), result, signature)?; }
            let state = unsafe { &mut *env.cast::<State>() };
            state.active_method = None; state.receiver_live = false; state.argument_live = false;
            state.class_live = false; state.argument_class_live = false;
            state.arrays.reset();
            call_index += 1;
            continue;
        }
        let result = if packet.kind == g::REF_SURFACE {
            let scope = scope?;
            let [generation, width, height] = packet.args;
            if unsafe { (scope.begin)(env.cast(), reference, generation as u32, width as i32, height as i32) } != 0 {
                return None;
            }
            let result = unsafe { call(function, env, receiver, signature, packet, reference, second, multi) };
            // End is mandatory even if the typed call reports a failure.
            let disposition = unsafe { (scope.end)(env.cast(), reference) };
            if scope.finish.is_some() {
                if !matches!(disposition, 0 | 1) { return None; }
                let words = [15u32, disposition as u32, generation as u32, width as u32, height as u32, 0];
                let boundary: [u8; 24] = core::array::from_fn(|i| words[i / 4].to_le_bytes()[i % 4]);
                // Combined services already dedicate FD7/8 to graphics.
                // The trusted lifetime boundary follows the same isolated
                // channel; JNI stdout remains exclusively typed control.
                let fd = if assets.is_some() && audio.is_some() { 7 } else { 1 };
                if unsafe { super::write(fd, boundary.as_ptr(), boundary.len()) } != boundary.len() as isize {
                    return None;
                }
            } else {
                if disposition == -2 {
                    let message = b"DDB installed Surface call refused: no completed native post\n";
                    unsafe { super::write(2, message.as_ptr(), message.len()); }
                }
                if disposition != 0 { return None; }
            }
            result?
        } else if packet.kind == g::REF_ASSET {
            let assets = assets?;
            if unsafe { (assets.begin)(env.cast(), reference) } != 0 { return None; }
            let result = unsafe { call(function, env, receiver, signature, packet, reference, second, multi) };
            if unsafe { (assets.end)(env.cast(), reference) } != 0 { return None; }
            asset_calls += 1;
            result?
        } else if packet.kind==g::REF_CONTEXT {
            let result=unsafe {call(function,env,receiver,signature,packet,reference,second,multi)};
            unsafe {context::finish(env,&mut *env.cast::<State>())?;}
            asset_calls+=1;
            result?
        } else {
            unsafe { call(function, env, receiver, signature, packet, reference, second, multi)? }
        };
        if !threads::finish_call() { return None; }
        unsafe {
            let state = &mut *env.cast::<State>();
            state.active_method = None;
            // Local guest class handles expire at every native return.
            state.class_live = false;
            state.argument_class_live = false;
            state.receiver_live = false;
            state.argument_live = false;
            state.multi_live = [false; 3];
            state.multi_class_live = [[false; MULTI_CLASS_GENERATIONS]; 3];
            state.multi_class_next = [0; 3];
            state.utf16.fill(0);
            state.utf8.fill(0);
            if state.failed || state.chars_borrowed || state.utf_borrowed || state.second.chars_borrowed || state.second.utf_borrowed || !g::result_valid(signature, result) {
                return None;
            }
            state.second.reset();
            state.callbacks.reset();
            state.object_arrays.reset();
        }
        if !write_result(result) { return None; }
        call_index += 1;
    }
}

pub(super) fn run(surface_mode: bool, asset_mode: bool, audio_mode: bool, thread_mode: bool, persistent: bool, callback_mode: bool) -> i32 {
    let Some(plan) = Plan::read(read_name) else { return 20; };
    if plan.methods[..plan.method_count].iter().any(|method| g::surface_signature(method.signature)) != surface_mode
        || plan.methods[..plan.method_count].iter().any(|method| g::asset_signature(method.signature)) != asset_mode
        || (surface_mode && asset_mode && !audio_mode) || thread_mode && (surface_mode || asset_mode || audio_mode) { return 20; }
    if callback_mode && (thread_mode || (!(surface_mode && asset_mode && audio_mode && persistent)
        && (surface_mode || asset_mode || audio_mode || plan.methods[..plan.method_count].iter().any(|method| !g::primitive_signature(method.signature))))) { return 20; }
    let scope = if surface_mode {
        let Some(scope) = (unsafe { surface_scope(persistent) }) else { return 26; };
        Some(scope)
    } else { None };
    let assets = if asset_mode {
        let Some(assets) = (unsafe { asset_scope() }) else { return 27; };
        Some(assets)
    } else { None };
    let audio = if audio_mode {
        let Some(finish) = (unsafe { audio_session() }) else { return 28; };
        Some(finish)
    } else { None };
    let context_mode=plan.methods[..plan.method_count].iter().any(|m|m.signature==g::CONTEXT_ASSETS);
    let functions = Native {
        reserved: [null_mut(); 4], get_version: Some(get_version), slot5: null_mut(),
        find_class: Some(find_class), slots7_20: [null_mut(); 14], new_global_ref: None,
        delete_global_ref: None, delete_local_ref: Some(delete_local), is_same_object: Some(same_object),
        slots25_30: [null_mut(); 6], get_object_class: Some(object_class), is_instance_of: None,
        get_method_id: if context_mode { Some(context::get_method_id) } else if callback_mode { Some(callbacks::get_method_id) } else { None }, slots34_35: [null_mut(); 2], call_object_method_a: if context_mode {Some(context::call_object)} else {None},
        slots37_50: [null_mut(); 14], call_int_method_a: if callback_mode { Some(callbacks::call_int_method_a) } else { None }, slots52_53: [null_mut(); 2], call_long_method_a: None, slots55_62: [null_mut(); 8], call_void_method_a: if callback_mode { Some(callbacks::call_void_method_a) } else { None }, slots64_112: [null_mut(); 49],
        get_static_method_id: None, slots114_118: [null_mut(); 5], call_static_boolean_method_a: None, slots120_162: [null_mut(); 43], new_string: Some(strings::new_string), get_string_length: Some(string_length), get_string_chars: Some(string_chars), release_string_chars: Some(release_chars), new_string_utf: Some(strings::new_string_utf),
        get_string_utf_length: Some(string_utf_length), get_string_utf_chars: Some(string_utf_chars), release_string_utf_chars: Some(release_utf_chars),
        get_array_length: Some(arrays::length), slot172: null_mut(), get_object_array_element: Some(object_arrays::get),
        slots174_175: [null_mut(); 2], new_byte_array: Some(arrays::new_byte), slots177_178: [null_mut(); 2], new_int_array: Some(arrays::new_int),
        slots180_199: [null_mut(); 20], get_byte_array_region: Some(arrays::get_byte_region), slots201_202: [null_mut(); 2],
        get_int_array_region: Some(arrays::get_int_region), slots204_207: [null_mut(); 4], set_byte_array_region: Some(arrays::set_byte_region),
        slots209_210: [null_mut(); 2], set_int_array_region: Some(arrays::set_int_region), slots212_214: [null_mut(); 3],
        register_natives: Some(register), unregister_natives: None, slots217_218: [null_mut(); 2], get_java_vm: Some(threads::owner_vm), slots220_227: [null_mut(); 8],
        exception_check: None,
    };
    let mut state = State { prefix: Env { slots: &functions }, plan, native: [null_mut(); MAX_METHODS],
        class_tokens: [0; MAX_CLASSES], startup_live: [false; MAX_CLASSES], receiver_tokens: [0; MAX_CALLS],
        argument_tokens: [0; MAX_CALLS], argument_class_tokens: [0; MAX_CALLS],
        multi_tokens: [[0; 3]; MAX_CALLS], multi_class_tokens: [[[0; MULTI_CLASS_GENERATIONS]; 3]; MAX_CALLS],
        multi_live: [false; 3], multi_class_live: [[false; MULTI_CLASS_GENERATIONS]; 3],
        multi_class_next: [0; 3],
        local_class_tokens: [0; MAX_CALLS], active_method: None, call: 0, class_live: false,
        argument_class_live: false, receiver_live: false, argument_live: false, packet: g::Call::primitives([0; 3]),
        utf16: [0; g::MAX_UTF16], utf8: [0; g::MAX_UTF8 + 1], chars_borrowed: false, utf_borrowed: false, arrays: arrays::Arrays::new(), object_arrays: object_arrays::Objects::new(), strings: strings::Strings::new(), second: strings::SecondInput::new(), callbacks: callbacks::Callbacks::new(callback_mode), context: context::ContextState::new(assets),
        ready: false, failed: false };
    let env = ptr::addr_of_mut!(state.prefix);
    let invoke = Invoke { reserved: [null_mut(); 3], destroy_vm: None, attach_current_thread: Some(threads::attach),
        detach_current_thread: Some(threads::detach), get_env: Some(threads::get_env), attach_current_thread_as_daemon: None };
    let mut vm = GeneralVm { prefix: Vm { slots: &invoke }, env };
    let worker_functions = Native { get_version: Some(threads::worker_version),
        get_java_vm: Some(threads::worker_vm), ..Native::empty() };
    // Each attachment receives a distinct guest Env address; no reused
    // stale worker Env aliases a later attachment.
    let mut worker_envs: [Env; threads::MAX_ATTACH] = core::array::from_fn(|_| Env { slots: &worker_functions });
    threads::initialize(ptr::addr_of_mut!(vm.prefix), env, worker_envs.as_mut_ptr(), thread_mode);
    // This same fixed path is staged by the existing signed exact graph gate.
    let library = unsafe { dlopen(b"/fixture/libddb_admitted_module.so\0".as_ptr(), 2) };
    if library.is_null() { return 21; }
    let symbol = unsafe { dlsym(library, b"JNI_OnLoad\0".as_ptr()) };
    if symbol.is_null() { return 22; }
    let on_load: OnLoadFn = unsafe { core::mem::transmute(symbol) };
    if unsafe { on_load(ptr::addr_of_mut!(vm.prefix), null_mut()) } != abi::VERSION
        || threads::failed() || state.failed || state.native[..state.plan.method_count].iter().any(|p| p.is_null()) {
        return 23;
    }
    state.ready = true;
    state.startup_live.fill(false);
    let mut ack = [0u8; 16];
    if !emit(b"GENERAL_READY\n") || read_name(&mut ack) != Some(5) || &ack[..5] != b"START" { return 24; }
    if calls(env, scope.as_ref(), assets.as_ref(), audio, thread_mode).is_some() { 0 } else { 25 }
}
