//! Bounded call-local read-only array references; no JVM pointers in guest.
use super::{g, ptr, Env, Handle, State, owner_state, read_name, MAX_CALLS};
use core::ptr::null_mut;
fn refusal() {
    let message=b"DDB JNI object array access refused: bounds, handle or local budget\n";
    unsafe { super::super::write(2,message.as_ptr(),message.len()); }
}

const MAX_LOCALS: usize = 32;
pub(super) struct Objects {
    ids: [u8; g::MAX_OBJECT_ARRAY],
    tokens: [[u8; MAX_LOCALS]; MAX_CALLS],
    kinds: [Option<(u8, usize)>; MAX_LOCALS],
    issued: usize,
}
impl Objects {
    pub const fn new() -> Self {
        Self { ids: [0; g::MAX_OBJECT_ARRAY], tokens: [[0; MAX_LOCALS]; MAX_CALLS], kinds: [None; MAX_LOCALS], issued: 0 }
    }
    pub fn reset(&mut self) {
        self.ids.fill(0);
        self.kinds.fill(None);
        self.issued = 0;
    }
    fn issue(&mut self, call: usize, identity: (u8, usize)) -> Option<Handle> {
        let slot = self.issued;
        *self.kinds.get_mut(slot)? = Some(identity);
        self.issued += 1;
        Some(ptr::addr_of_mut!(self.tokens[call][slot]).cast())
    }
    pub fn identity(&mut self, call: usize, object: Handle) -> Option<(u8, usize)> {
        (0..self.issued).find(|&i| ptr::addr_of_mut!(self.tokens[call][i]).cast() == object).and_then(|i| self.kinds[i])
    }
    pub fn delete(&mut self, call: usize, object: Handle) -> bool {
        (0..self.issued).find(|&i| ptr::addr_of_mut!(self.tokens[call][i]).cast() == object)
            .is_some_and(|i| self.kinds[i].take().is_some())
    }
}
pub(super) fn read_input(state: &mut State, method: &g::Method) -> Option<()> {
    let mut hex = [0; g::MAX_OBJECT_ARRAY * 2 + 1];
    let count = read_name(&mut hex)?;
    g::object_array_ids(method, state.packet, &hex[..count], &mut state.object_arrays.ids)
}
pub(super) fn length(state: &mut State, array: Handle) -> Option<i32> {
    state.active_method?;
    (state.packet.kind == g::REF_OBJECT_ARRAY && state.argument_live
        && array == ptr::addr_of_mut!(state.argument_tokens[state.call]).cast()).then_some(state.packet.args[0] as i32)
}
pub(super) unsafe extern "system" fn get(env: *mut Env, array: Handle, index: i32) -> Handle {
    let Some(s) = owner_state(env) else { return null_mut(); };
    let value = (|| {
        let len = length(s, array)?;
        if !(0..len).contains(&index) { return None; }
        let id = s.object_arrays.ids[index as usize];
        if id == 0 { return Some(null_mut()); }
        let identity = (1, if id == 1 { 0 } else { usize::from(id) });
        s.object_arrays.issue(s.call, identity)
    })();
    value.unwrap_or_else(|| { refusal(); s.failed = true; null_mut() })
}
pub(super) fn class(state: &mut State, object: Handle) -> Option<Handle> {
    let method = state.plan.methods[state.active_method?];
    if !g::object_array_signature(method.signature) { return None; }
    let id = if length(state, object).is_some() { g::NO_OWNER + 16 + method.reference_class }
        else if state.object_arrays.identity(state.call, object).is_some_and(|(kind, _)| kind == 1) { method.reference_class }
        else { return None; };
    Some(state.object_arrays.issue(state.call, (2, id)).unwrap_or_else(|| { refusal(); state.failed = true; null_mut() }))
}
