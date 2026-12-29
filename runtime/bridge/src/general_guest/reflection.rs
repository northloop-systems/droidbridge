//! A call of JNIBridge.invoke by real Java code. What its class, its method and its
//! arguments are, only the Java side knows, so ask it. No address goes there, only
//! the numbers of these references: 1 is the receiver, 2 the class, 3 the method and
//! 4 the array of arguments. More come with the answers. 0 is null.
use super::{super::complain, g, references::Ref, wire, Handle, State};
use core::ptr::{self, null_mut};

const SLOTS: usize = g::REFLECTION_SLOTS;
const HEX: &[u8; SLOTS] = b"0123456789abcdef";
const ARRAY: usize = 4;

pub(super) struct Scope { tokens: [[u8; SLOTS]; g::MAX_CALLS], live: [bool; SLOTS] }
impl Scope {
    pub const fn new() -> Self { Self { tokens: [[0; SLOTS]; g::MAX_CALLS], live: [false; SLOTS] } }
    pub fn clear(&mut self) { self.live.fill(false); }
}
pub(super) fn active(state: &State) -> bool { state.active_method.is_some() && state.packet.kind == g::REF_REFLECTION }

fn token(state: &State, slot: usize) -> Handle {
    if !state.reflection.live[slot] { return null_mut(); }
    if slot == 1 { return state.references.handle(Ref::Receiver); }
    ptr::from_ref(&state.reflection.tokens[state.references.call()][slot]).cast_mut().cast()
}
fn slot(state: &State, h: Handle) -> Option<usize> {
    if h.is_null() { return Some(0); }
    (1..SLOTS).find(|&i| token(state, i) == h)
}
/// Ask the Java side to do something with one or two of them.
fn ask(what: u8, a: usize, b: usize) -> Option<usize> {
    let line = [b'R', what, *HEX.get(a)?, *HEX.get(b)?];
    g::reflection_command(&line)?;
    if !wire::say(format_args!("{}", line.escape_ascii())) { return None; }
    if what == b'Z' { return Some(0); }
    let mut reply = [0; 3];
    let &[b'V', answer] = wire::line(&mut reply)? else { return None; };
    g::hex_value(answer).map(usize::from)
}
/// The same for a new reference.
fn reference(state: &mut State, what: u8, a: usize, b: usize) -> Option<Handle> {
    let new = ask(what, a, b)?;
    if new == 0 && what == b'E' { return Some(null_mut()); }
    if new <= ARRAY || state.reflection.live[new] { return None; }
    state.reflection.live[new] = true;
    Some(token(state, new))
}
fn checked<T>(state: &mut State, otherwise: T, work: impl FnOnce(&mut State) -> Option<T>) -> T {
    if let Some(value) = (active(state) && !state.failed).then(|| work(state)).flatten() { return value; }
    state.refuse("a reflected call with an unknown reference");
    otherwise
}

pub(super) fn same(state: &mut State, a: Handle, b: Handle) -> u8 {
    checked(state, 0, |s| ask(b'S', slot(s, a)?, slot(s, b)?).filter(|same| *same <= 1).map(|same| same as u8))
}
pub(super) fn delete(state: &mut State, h: Handle) {
    checked(state, (), |s| {
        let slot = slot(s, h)?;
        if ask(b'D', slot, 0)? != 0 { return None; }
        s.reflection.live[slot] = false;
        Some(())
    });
}
pub(super) fn class(state: &mut State, h: Handle) -> Handle { checked(state, null_mut(), |s| reference(s, b'C', slot(s, h)?, 0)) }
pub(super) fn length(state: &mut State, array: Handle) -> i32 { checked(state, -1, |s| (slot(s, array)? == ARRAY).then_some(s.packet.args[2] as i32)) }
pub(super) fn element(state: &mut State, array: Handle, index: i32) -> Option<Handle> {
    checked(state, None, |s| {
        if slot(s, array)? != ARRAY || index < 0 || i64::from(index) >= s.packet.args[2] { return None; }
        reference(s, b'E', ARRAY, index as usize).map(Some)
    })
}

/// The class, the method and the array for the app. Each may be null.
pub(super) fn prepare(state: &mut State) -> [Handle; 3] {
    let [_, there, length] = state.packet.args;
    state.reflection.live[1..=ARRAY].copy_from_slice(&[true, there & 1 != 0, there & 2 != 0, length >= 0]);
    [2, 3, ARRAY].map(|slot| token(state, slot))
}
pub(super) fn receipt(state: &State, returned: Handle) -> Option<()> {
    let Some(slot) = slot(state, returned) else { complain("The app returned an object that this call does not have"); return None; };
    ask(b'Z', slot, 0).map(|_| ())
}
