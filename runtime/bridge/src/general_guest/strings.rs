//! Java strings. The ones that a call passes or returns go to the other side and
//! belong to that call. All others are in the pool.
use super::{super::{bytes, complain}, g, log::note_text, owner_state, pool, references::Ref, wire, Env, Handle, State};
use core::{ffi::c_char, ptr::{self, null_mut}, slice::from_raw_parts};

/// Text of one call, as UTF-16 and as Java's kind of UTF-8.
pub(super) struct Text {
    units: [u16; g::MAX_UTF16], unit_len: usize,
    bytes: [u8; g::MAX_UTF8 + 1], byte_len: usize,
    chars_borrowed: bool, utf_borrowed: bool,
}
/// The strings that a call can have.
#[derive(Clone, Copy)]
pub(super) enum Holder { First, Second, Made }
pub(super) fn holder(which: Ref) -> Option<Holder> {
    match which { Ref::Argument => Some(Holder::First), Ref::Second => Some(Holder::Second), Ref::Text => Some(Holder::Made), _ => None }
}
impl Text {
    pub const fn new() -> Self {
        Self { units: [0; g::MAX_UTF16], unit_len: 0, bytes: [0; g::MAX_UTF8 + 1], byte_len: 0, chars_borrowed: false, utf_borrowed: false }
    }
    /// Whether the app has not released what it got of it.
    pub fn borrowed(&self) -> bool { self.chars_borrowed || self.utf_borrowed }
    fn units(&self) -> &[u16] { &self.units[..self.unit_len] }
    fn bytes(&self) -> &[u8] { &self.bytes[..self.byte_len] }
    pub fn same(&self, other: &Self) -> bool { self.units() == other.units() && self.bytes() == other.bytes() }
    /// Remove what is there, which may be private.
    pub fn clear(&mut self) {
        self.units[..self.unit_len].fill(0);
        self.bytes[..self.byte_len].fill(0);
        (self.unit_len, self.byte_len, self.chars_borrowed, self.utf_borrowed) = (0, 0, false, false);
    }
    fn set_length(&mut self, units: usize, bytes: usize) { (self.unit_len, self.byte_len) = (units, bytes); self.bytes[bytes] = 0; }
    /// Read both forms from the other side.
    pub fn receive(&mut self, units: usize, bytes: usize) -> Option<()> {
        let mut hex = [0; g::MAX_HEX + 1];
        let line = wire::line(&mut hex)?;
        if line.len() != units * 4 { return None; }
        for (unit, digits) in self.units.iter_mut().zip(line.chunks_exact(4)) {
            *unit = u16::from_be_bytes([g::hex_byte(&digits[..2])?, g::hex_byte(&digits[2..])?]);
        }
        let line = wire::line(&mut hex)?;
        if line.len() != bytes * 2 { return None; }
        for (byte, digits) in self.bytes.iter_mut().zip(line.chunks_exact(2)) { *byte = g::hex_byte(digits)?; }
        self.set_length(units, bytes);
        g::representations_match(self.units(), self.bytes()).then_some(())
    }
    fn send(&self) -> bool {
        g::representations_match(self.units(), self.bytes()) && wire::hex(self.units().iter().flat_map(|u| u.to_be_bytes())) && wire::hex(self.bytes().iter().copied())
    }
}

/// Long strings are usually saved data or access tokens, so keep them private.
unsafe fn log_text(text: *const c_char) { if bytes(text).len() <= 100 { note_text(text); } }
/// Whether the app makes the string that it is about to return.
fn returning(state: &State) -> bool {
    state.ready && !state.failed && state.made.is_none() && state.active_method.is_some_and(|id| matches!(state.plan.methods[id].signature, 30 | 31))
}
fn commit(state: &mut State, kind: usize, units: usize, bytes: usize) -> Handle {
    state.texts[Holder::Made as usize].set_length(units, bytes);
    state.made = Some(kind);
    state.references.open(Ref::Text)
}

pub(super) unsafe extern "system" fn new_string(env: *mut Env, units: *const u16, length: i32) -> Handle {
    let Some(state) = owner_state(env) else { return null_mut(); };
    let made = (|| {
        let length = usize::try_from(length).ok().filter(|l| *l <= pool::LONGEST / 3 && (*l == 0 || !units.is_null()))?;
        let units = if length == 0 { &[] } else { from_raw_parts(units, length) };
        if !returning(state) {
            let text = pool::intern_units(units)?;
            log_text(text.cast());
            return Some(text);
        }
        let text = &mut state.texts[Holder::Made as usize];
        text.units.get_mut(..length)?.copy_from_slice(units);
        let bytes = g::encode_mutf8(units, &mut text.bytes[..g::MAX_UTF8])?;
        Some(commit(state, g::STRING_NEW_UTF16, length, bytes))
    })();
    made.unwrap_or_else(|| { state.refuse("NewString: too long, or no text"); null_mut() })
}
pub(super) unsafe extern "system" fn new_string_utf(env: *mut Env, text: *const c_char) -> Handle {
    log_text(text);
    let Some(state) = owner_state(env) else { return null_mut(); };
    let made = (|| {
        if !returning(state) { return pool::intern(text); }
        if text.is_null() { return None; }
        let (from, to) = (bytes(text), &mut state.texts[Holder::Made as usize]);
        to.bytes[..g::MAX_UTF8].get_mut(..from.len())?.copy_from_slice(from);
        let units = g::decode_mutf8(from, &mut to.units)?;
        Some(commit(state, g::STRING_NEW_UTF8, units, from.len()))
    })();
    made.unwrap_or_else(|| { state.refuse("NewStringUTF: too long, or not Java's UTF-8"); null_mut() })
}

/// Use the text of a string that belongs to this call.
unsafe fn with<T>(env: *mut Env, string: Handle, otherwise: T, look: impl FnOnce(&mut Text) -> Option<T>) -> T {
    let Some(state) = owner_state(env) else { return otherwise; };
    let holder = state.references.find(string).and_then(holder).filter(|h| !matches!(h, Holder::First) || state.packet.kind == g::REF_STRING);
    holder.and_then(|holder| look(&mut state.texts[holder as usize])).unwrap_or_else(|| { state.refuse("a string that this call does not have, or that is in use"); otherwise })
}

pub(super) unsafe extern "system" fn length(env: *mut Env, string: Handle) -> i32 {
    if pool::contains(string) { return pool::units(string).map_or(0, |(_, count)| count as i32); }
    with(env, string, -1, |text| Some(text.unit_len as i32))
}
pub(super) unsafe extern "system" fn utf_length(env: *mut Env, string: Handle) -> i32 {
    if pool::contains(string) { return bytes(string.cast()).len() as i32; }
    with(env, string, -1, |text| Some(text.byte_len as i32))
}
/// Tell the app whether it got a copy, if it wants to know.
unsafe fn copied(to: *mut u8, copy: bool) { if !to.is_null() { to.write(u8::from(copy)); } }
pub(super) unsafe extern "system" fn chars(env: *mut Env, string: Handle, copy: *mut u8) -> *const u16 {
    copied(copy, true);
    if pool::contains(string) { return pool::lend_units(string); }
    with(env, string, ptr::null(), |text| (!core::mem::replace(&mut text.chars_borrowed, true)).then_some(text.units.as_ptr()))
}
pub(super) unsafe extern "system" fn utf_chars(env: *mut Env, string: Handle, copy: *mut u8) -> *const c_char {
    let pooled = pool::contains(string);
    copied(copy, !pooled);
    if pooled { return string.cast(); }
    with(env, string, ptr::null(), |text| (!core::mem::replace(&mut text.utf_borrowed, true)).then_some(text.bytes.as_ptr().cast()))
}
pub(super) unsafe extern "system" fn release_chars(env: *mut Env, string: Handle, chars: *const u16) {
    if pool::contains(string) { return pool::drop_units(chars); }
    with(env, string, (), |text| (chars == text.units.as_ptr() && core::mem::take(&mut text.chars_borrowed)).then_some(()));
}
pub(super) unsafe extern "system" fn release_utf_chars(env: *mut Env, string: Handle, chars: *const c_char) {
    if pool::contains(string) { return; }
    with(env, string, (), |text| (chars == text.bytes.as_ptr().cast() && core::mem::take(&mut text.utf_borrowed)).then_some(()));
}

/// Tell the other side which string a method returned.
pub(super) fn receipt(state: &State, returned: Handle, signature: usize) -> Option<()> {
    if state.failed || state.texts.iter().any(Text::borrowed) { return None; }
    let (kind, text) = match state.references.find(returned) {
        _ if returned.is_null() => (g::STRING_NULL, None),
        Some(Ref::Argument) if state.packet.kind == g::REF_STRING => (g::STRING_INPUT, Some(Holder::First)),
        Some(Ref::Text) => (state.made?, Some(Holder::Made)),
        _ => { complain("The app returned a string that this call does not have"); return None; }
    };
    let text = text.map(|t| &state.texts[t as usize]);
    let receipt = g::StringReceipt { kind, utf16: text.map_or(0, |t| t.unit_len), utf8: text.map_or(0, |t| t.byte_len) };
    let made = text.filter(|_| matches!(kind, g::STRING_NEW_UTF16 | g::STRING_NEW_UTF8));
    (receipt.valid(signature, state.packet) && wire::say(format_args!("GENERAL_STRING_RESULT {kind} {} {}", receipt.utf16, receipt.utf8))
        && made.is_none_or(Text::send)).then_some(())
}
