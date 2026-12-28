// Owner-frame JNI method IDs. Tokens are private, distinct for every
// call/slot, and cannot select arbitrary JVM classes or native pointers.
use super::{abi, g, Env, Handle, State, owner_state, emit, read_name, ptr};
use super::super::write;
use core::ffi::{c_char, c_void};

pub(super) struct Callbacks {
    pub enabled: bool,
    tokens: [[u8; g::MAX_CALLBACK_METHODS]; g::MAX_CALLS],
    kinds: [usize; g::MAX_CALLBACK_METHODS],
    count: usize,
    controls: usize,
}
impl Callbacks {
    pub const fn new(enabled: bool) -> Self {
        Self { enabled, tokens: [[0; g::MAX_CALLBACK_METHODS]; g::MAX_CALLS],
            kinds: [0; g::MAX_CALLBACK_METHODS], count: 0, controls: 0 }
    }
    pub fn reset(&mut self) { self.count = 0; self.controls = 0; self.kinds.fill(0); }
}
fn fail(state: &mut State, message: &[u8]) {
    state.failed = true;
    unsafe { write(2, message.as_ptr(), message.len()); }
}
fn allowed(state: &mut State) -> bool {
    state.callbacks.enabled && !state.failed && state.active_method.is_some_and(|id| {
        let method = state.plan.methods[id];
        !method.is_static && g::primitive_signature(method.signature)
    }) && state.callbacks.controls < g::MAX_CALLBACK_CONTROLS
}
unsafe fn c_bytes<'a>(mut input: *const c_char, out: &'a mut [u8]) -> Option<&'a [u8]> {
    if input.is_null() { return None; }
    for i in 0..out.len() {
        let byte = input.read() as u8;
        if byte == 0 { return Some(&out[..i]); }
        if i + 1 == out.len() { return None; }
        out[i] = byte;
        input = input.add(1);
    }
    None
}
fn number(value: i64) -> bool {
    let mut digits = [0u8; 20];
    let mut n = value.unsigned_abs();
    let mut pos = digits.len();
    loop {
        pos -= 1; digits[pos] = b'0' + (n % 10) as u8; n /= 10;
        if n == 0 { break; }
    }
    if value < 0 { pos -= 1; digits[pos] = b'-'; }
    emit(&digits[pos..])
}
pub(super) unsafe extern "system" fn get_method_id(env: *mut Env, class: Handle, name: *const c_char, signature: *const c_char) -> Handle {
    let Some(state) = owner_state(env) else { return ptr::null_mut(); };
    let result = (|| {
        if !allowed(state) || !state.class_live || class != ptr::addr_of_mut!(state.local_class_tokens[state.call]).cast()
            || state.callbacks.count == g::MAX_CALLBACK_METHODS { return None; }
        let mut label = [0; g::MAX_CALLBACK_NAME + 1];
        let name = c_bytes(name, &mut label)?;
        if !abi::valid_identifier(name) { return None; }
        let mut sig = [0; 6];
        let signature = c_bytes(signature, &mut sig)?;
        let kind = g::CALLBACK_SIGNATURES.iter().position(|value| &value[..value.len()-1] == signature)?;
        let slot = state.callbacks.count;
        state.callbacks.controls += 1;
        if !emit(b"CALLBACK_LOOKUP ") || !number(slot as i64) || !emit(b" ") || !number(kind as i64)
            || !emit(b" ") || !emit(name) || !emit(b"\n") { return None; }
        let mut reply = [0; 64];
        let len = read_name(&mut reply)?;
        let mut fields = reply[..len].split(|&b| b == b' ');
        if fields.next()? != b"CALLBACK_METHOD" || g::index(fields.next()?)? != slot || fields.next().is_some() { return None; }
        state.callbacks.kinds[slot] = kind;
        state.callbacks.count += 1;
        Some(ptr::addr_of_mut!(state.callbacks.tokens[state.call][slot]).cast())
    })();
    result.unwrap_or_else(|| {
        fail(state, b"DDB JNI callback lookup refused: unadmitted class, method signature or scope\n");
        ptr::null_mut()
    })
}
#[repr(C)]
union JValue { int: i32, align: i64 }
unsafe fn invoke(env: *mut Env, receiver: Handle, method: Handle, args: *const c_void, int_result: bool) -> Option<i32> {
    let state = owner_state(env)?;
    let result = (|| {
        if !allowed(state) || !state.receiver_live || receiver != ptr::addr_of_mut!(state.receiver_tokens[state.call]).cast() { return None; }
        let slot = (0..state.callbacks.count).find(|&i| method == ptr::addr_of_mut!(state.callbacks.tokens[state.call][i]).cast())?;
        let kind = state.callbacks.kinds[slot];
        if (kind % 2 == 1) != int_result || (kind >= 2 && args.is_null()) { return None; }
        // A zero-argument JValue pointer is ignored by JNI.
        let value = if kind >= 2 { (*(args.cast::<JValue>())).int } else { 0 };
        state.callbacks.controls += 1;
        if !emit(b"CALLBACK_INVOKE ") || !number(slot as i64) || !emit(b" ") || !number(kind as i64)
            || !emit(b" ") || !number(i64::from(value)) || !emit(b"\n") { return None; }
        let mut reply = [0; 64];
        let n = read_name(&mut reply)?;
        let mut fields = reply[..n].split(|&b| b == b' ');
        if fields.next()? != b"CALLBACK_VALUE" || g::index(fields.next()?)? != slot { return None; }
        let value = g::integer(fields.next()?)?;
        if fields.next().is_some() || !g::callback_value_valid(kind, value, true) { return None; }
        Some(value as i32)
    })();
    if result.is_none() { fail(state, b"DDB JNI callback invocation refused: stale method, receiver, return kind or scope\n"); }
    result
}
pub(super) unsafe extern "system" fn call_int_method_a(env: *mut Env, receiver: Handle, method: Handle, args: *const c_void) -> i32 {
    invoke(env, receiver, method, args, true).unwrap_or(0)
}
pub(super) unsafe extern "system" fn call_void_method_a(env: *mut Env, receiver: Handle, method: Handle, args: *const c_void) {
    let _ = invoke(env, receiver, method, args, false);
}
