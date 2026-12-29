//! References that the app has for the length of one call. Each is the address of a
//! byte here, different for every call, so that the app cannot use an old one by
//! mistake. What they stand for, only the other side knows.
use super::{g::{MAX_CALLS, NO_OWNER, REF_ASSET, REF_BYTE_ARRAY, REF_INT_ARRAY, REF_STRING, REF_SURFACE}, reflection, Handle, State};
use core::ptr;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Ref {
    /// What the method was called on: an object, or the class of a static method.
    Receiver, ReceiverClass,
    Argument, ArgumentClass,
    /// A second string.
    Second, SecondClass,
    /// What the app made, to return it.
    Text, TextClass,
    Array, ArrayClass,
}
use Ref::*;
const ALL: [Ref; 10] = [Receiver, ReceiverClass, Argument, ArgumentClass, Second, SecondClass, Text, TextClass, Array, ArrayClass];
impl Ref {
    fn class(self) -> Option<Self> {
        Some(match self { Receiver => ReceiverClass, Argument => ArgumentClass, Second => SecondClass, Text => TextClass, Array => ArrayClass, _ => return None })
    }
}

pub(super) struct References {
    tokens: [[u8; MAX_CALLS]; ALL.len()],
    live: [bool; ALL.len()],
    call: usize,
    /// How many of them earlier calls may have given out.
    issued: usize,
}
impl References {
    pub const fn new() -> Self { Self { tokens: [[0; MAX_CALLS]; ALL.len()], live: [false; ALL.len()], call: 0, issued: 0 } }
    /// Begin call `n`. After very many calls their references are used again, but
    /// not those of the first calls: the app may keep some from its start.
    pub fn begin(&mut self, n: usize) {
        self.issued = n.min(MAX_CALLS);
        self.call = if n < MAX_CALLS { n } else { MAX_CALLS / 2 + n % (MAX_CALLS / 2) };
        self.live.fill(false);
    }
    pub fn end(&mut self) { self.live.fill(false); }
    pub fn call(&self) -> usize { self.call }
    pub fn live(&self, which: Ref) -> bool { self.live[which as usize] }
    pub fn close(&mut self, which: Ref) { self.live[which as usize] = false; }
    pub fn open(&mut self, which: Ref) -> Handle { self.live[which as usize] = true; self.handle(which) }
    /// Open it if it should be there, or give null.
    pub fn open_if(&mut self, which: Ref, there: bool) -> Handle { if there { self.open(which) } else { ptr::null_mut() } }
    pub fn handle(&self, which: Ref) -> Handle { ptr::from_ref(&self.tokens[which as usize][self.call]).cast_mut().cast() }
    /// What a reference of this call is.
    pub fn find(&self, h: Handle) -> Option<Ref> { ALL.into_iter().find(|r| self.live(*r) && self.handle(*r) == h) }
    /// Whether an earlier call gave this for a receiver or an argument.
    pub fn earlier(&self, which: Ref, h: Handle) -> bool {
        self.tokens[which as usize][..self.issued].iter().any(|token| ptr::eq(ptr::from_ref(token).cast(), h.cast_const()))
    }
}

/// Which object or class a reference stands for, as far as the other side has said.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Identity { Null, Object(usize), Class(usize) }
/// Classes that are not of the app follow after its own.
const STRING: usize = NO_OWNER;
const SURFACE: usize = NO_OWNER + 1;
const BYTES: usize = NO_OWNER + 2;
const INTS: usize = NO_OWNER + 3;
const ASSETS: usize = NO_OWNER + 4;
fn class_of(kind: usize, owner: usize) -> usize {
    match kind { REF_STRING => STRING, REF_SURFACE => SURFACE, REF_BYTE_ARRAY => BYTES, REF_INT_ARRAY => INTS, REF_ASSET => ASSETS, _ => owner }
}

impl State {
    pub(super) fn identity(&self, h: Handle) -> Option<Identity> {
        use Identity::*;
        if h.is_null() { return Some(Null); }
        if !self.ready { return self.class_owner(h).map(Class); }
        let method = &self.plan.methods[self.active_method?];
        Some(match self.references.find(h)? {
            Receiver if method.is_static => Class(method.owner),
            Receiver => Object(0),
            Argument => Object(if self.packet.alias { 0 } else { 1 }),
            Array => Object(2),
            Text => Object(3),
            Second => Object(if self.second.alias { 1 } else { 4 }),
            ReceiverClass => Class(method.owner),
            ArgumentClass => Class(class_of(self.packet.kind, self.packet.owner)),
            SecondClass | TextClass => Class(STRING),
            ArrayClass => Class(class_of(self.arrays.output_kind, NO_OWNER)),
        })
    }
    /// A reference to the class of an object, if the app does not have one yet.
    pub(super) fn open_class(&mut self, object: Handle) -> Option<Handle> {
        let class = self.references.find(object)?.class()?;
        (!self.references.live(class)).then(|| self.references.open(class))
    }
    /// Text that the app still uses keeps its reference.
    fn borrowed(&self, which: Ref) -> bool {
        super::strings::holder(which).is_some_and(|text| self.texts[text as usize].borrowed())
    }
    /// The app no longer needs a reference.
    pub(super) fn close(&mut self, h: Handle) {
        if h.is_null() { return; }
        if reflection::active(self) { return reflection::delete(self, h); }
        if !self.ready {
            if let Some(owner) = self.class_owner(h) { self.startup_live[owner] = false; return; }
        } else if let Some(which) = self.references.find(h).filter(|which| !self.borrowed(*which)) {
            return self.references.close(which);
        }
        self.refuse("DeleteLocalRef of an unknown reference");
    }
    /// Which class of the plan a reference from JNI_OnLoad is.
    pub(super) fn class_owner(&self, class: Handle) -> Option<usize> {
        (0..self.plan.class_count).find(|&owner| self.startup_live[owner] && self.startup_class(owner) == class)
    }
    pub(super) fn startup_class(&self, owner: usize) -> Handle { ptr::from_ref(&self.class_tokens[owner]).cast_mut().cast() }
}
