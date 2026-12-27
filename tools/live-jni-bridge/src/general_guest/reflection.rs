//! Local tokens are unique per call. Only numeric slot IDs reach the host.
use super::{emit, equals, g, owner_state, read_name, Env, Handle, State, MAX_CALLS};
use core::{ffi::{c_char, c_void}, ptr};

fn diagnostic(message: &[u8]) { unsafe { super::super::write(2, message.as_ptr(), message.len()); } }

const HEX: &[u8; 16] = b"0123456789abcdef";
const SLOTS: usize = g::REFLECTION_SLOTS;

pub(super) struct Scope {
    tokens: [[u8; SLOTS]; MAX_CALLS],
    methods: [[u8; g::METHOD_GETTERS.len()]; MAX_CALLS],
    live: [bool; SLOTS],
    method_classes: [bool; SLOTS],
    resolved: [bool; g::METHOD_GETTERS.len()],
}

impl Scope {
    pub const fn new() -> Self {
        Self {
            tokens: [[0; SLOTS]; MAX_CALLS], methods: [[0; g::METHOD_GETTERS.len()]; MAX_CALLS],
            live: [false; SLOTS], method_classes: [false; SLOTS],
            resolved: [false; g::METHOD_GETTERS.len()],
        }
    }
}

pub(super) fn active(state: &State) -> bool {
    state.active_method.is_some() && state.packet.kind == g::REF_REFLECTION
}

fn token(state: &mut State, id: usize) -> Handle {
    if !state.reflection.live[id] { return ptr::null_mut(); }
    if id == 1 { return ptr::addr_of_mut!(state.receiver_tokens[state.call]).cast(); }
    ptr::addr_of_mut!(state.reflection.tokens[state.call][id]).cast()
}

fn slot(state: &mut State, handle: Handle) -> Option<usize> {
    if handle.is_null() { return Some(0); }
    (1..SLOTS).find(|&i| token(state, i) == handle)
}

fn command(op: u8, a: usize, b: usize) -> Option<usize> {
    let line = [b'R', op, *HEX.get(a)?, *HEX.get(b)?];
    g::reflection_command(&line)?;
    if !emit(&line) || !emit(b"\n") { return None; }
    if op == b'Z' { return Some(0); }
    let mut reply = [0u8; 3];
    if read_name(&mut reply)? != 2 || reply[0] != b'V' { return None; }
    Some(g::hex_value(reply[1])? as usize)
}

fn reference(state: &mut State, op: u8, a: usize, b: usize) -> Option<Handle> {
    let id = command(op, a, b)?;
    if id == 0 && op == b'E' { return Some(ptr::null_mut()); }
    if id < 5 || state.reflection.live[id] { return None; }
    state.reflection.live[id] = true;
    state.reflection.method_classes[id] = op == b'C' && a == 3;
    Some(token(state, id))
}

fn checked<T>(state: &mut State, failed: T, operation: impl FnOnce(&mut State) -> Option<T>) -> T {
    if active(state) && !state.failed {
        if let Some(value) = operation(state) { return value; }
    }
    state.failed = true;
    failed
}

pub(super) fn same(state: &mut State, a: Handle, b: Handle) -> u8 {
    checked(state, 0, |s| {
        let result = command(b'S', slot(s, a)?, slot(s, b)?)?;
        (result <= 1).then_some(result as u8)
    })
}

pub(super) fn delete(state: &mut State, value: Handle) {
    checked(state, (), |s| {
        let id = slot(s, value)?;
        if command(b'D', id, 0)? != 0 { return None; }
        s.reflection.live[id] = false;
        Some(())
    })
}

pub(super) fn class(state: &mut State, value: Handle) -> Handle {
    checked(state, ptr::null_mut(), |s| {
        let id = slot(s, value)?;
        reference(s, b'C', id, 0)
    })
}

pub(super) fn length(state: &mut State, value: Handle) -> i32 {
    checked(state, -1, |s| (slot(s, value)? == 4).then_some(s.packet.args[2] as i32))
}

pub(super) unsafe extern "system" fn element(env: *mut Env, array: Handle, index: i32) -> Handle {
    let Some(state) = owner_state(env) else { return ptr::null_mut(); };
    checked(state, ptr::null_mut(), |s| {
        if slot(s, array)? != 4 || index < 0 || index as i64 >= s.packet.args[2] { return None; }
        reference(s, b'E', 4, index as usize)
    })
}

pub(super) unsafe extern "system" fn method_id(
    env: *mut Env, class: Handle, name: *const c_char, descriptor: *const c_char,
) -> Handle {
    let Some(state) = owner_state(env) else { return ptr::null_mut(); };
    checked(state, ptr::null_mut(), |s| {
        let id = slot(s, class)?;
        if !s.reflection.method_classes[id] { return None; }
        let getter = g::METHOD_GETTERS.iter().position(|&(n, d)| equals(name, n) && equals(descriptor, d))
            .or_else(|| { diagnostic(b"DDB JNI reflection refused: unsupported Method getter\n"); None })?;
        s.reflection.resolved[getter] = true;
        Some(ptr::addr_of_mut!(s.reflection.methods[s.call][getter]).cast())
    })
}

pub(super) unsafe extern "system" fn call_object(
    env: *mut Env, target: Handle, method: Handle, _: *const c_void,
) -> Handle {
    let Some(state) = owner_state(env) else { return ptr::null_mut(); };
    checked(state, ptr::null_mut(), |s| {
        if slot(s, target)? != 3 { return None; }
        let getter = (0..g::METHOD_GETTERS.len()).find(|&i| s.reflection.resolved[i]
            && method == ptr::addr_of_mut!(s.reflection.methods[s.call][i]).cast())?;
        reference(s, b'M', 3, getter)
    })
}

pub(super) unsafe fn invoke(env: *mut Env, function: Handle, receiver: Handle) -> Option<Handle> {
    let (key, class, method, array) = {
        let s = owner_state(env)?;
        let [key, mask, len] = s.packet.args;
        s.reflection.live.fill(false);
        s.reflection.live[1..5].copy_from_slice(&[true, mask & 1 != 0, mask & 2 != 0, len >= 0]);
        s.reflection.method_classes.fill(false);
        s.reflection.resolved.fill(false);
        (key, token(s, 2), token(s, 3), token(s, 4))
    };
    type Invoke = unsafe extern "system" fn(*mut Env, Handle, i64, Handle, Handle, Handle) -> Handle;
    Some(core::mem::transmute::<Handle, Invoke>(function)(env, receiver, key, class, method, array))
}

pub(super) unsafe fn finish(env: *mut Env, result: Handle) -> Option<()> {
    let s = owner_state(env)?;
    if s.failed || !active(s) { return None; }
    let id = slot(s, result).or_else(|| {
        diagnostic(b"DDB JNI reflection refused: stale or foreign local return\n");
        None
    })?;
    command(b'Z', id, 0)?;
    s.active_method = None;
    s.receiver_live = false;
    s.reflection.live.fill(false);
    Some(())
}
