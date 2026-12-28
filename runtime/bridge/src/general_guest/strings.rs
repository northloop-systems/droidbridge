//! Call-scoped guest Java String construction, checked against canonical JNI
//! UTF-16/modified UTF-8 semantics. No live JVM references in guest memory.
use super::{State, Env, Handle, emit, g, MAX_CALLS, ptr, owner_state};
use super::super::write;
use core::ffi::c_char;

pub(super) struct Strings {
    pub units: [u16; g::MAX_UTF16],
    pub bytes: [u8; g::MAX_UTF8 + 1],
    pub token: [u8; MAX_CALLS],
    pub class_token: [u8; MAX_CALLS],
    pub kind: usize,
    pub unit_len: usize,
    pub byte_len: usize,
    pub allocated: bool,
    pub live: bool,
    pub class_live: bool,
    pub chars_borrowed: bool,
    pub utf_borrowed: bool,
}
impl Strings {
    pub const fn new() -> Self {
        Self { units: [0; g::MAX_UTF16], bytes: [0; g::MAX_UTF8+1], token: [0; MAX_CALLS],
            class_token: [0; MAX_CALLS], kind: 0, unit_len: 0, byte_len: 0, allocated: false,
            live: false, class_live: false, chars_borrowed: false, utf_borrowed: false }
    }
    pub fn reset(&mut self) {
        self.units.fill(0); self.bytes.fill(0); self.kind = 0; self.unit_len = 0; self.byte_len = 0;
        self.allocated = false; self.live = false; self.class_live = false;
        self.chars_borrowed = false; self.utf_borrowed = false;
    }
}

/// Independent, call-scoped second String parameter. Equal JVM identity
/// never implies equal local handles, buffers, or release obligations.
pub(super) struct SecondInput {
    pub header: g::SecondString,
    pub units: [u16; g::MAX_UTF16],
    pub bytes: [u8; g::MAX_UTF8+1],
    pub token: [u8; MAX_CALLS],
    pub class_token: [u8; MAX_CALLS],
    pub live: bool,
    pub class_live: bool,
    pub chars_borrowed: bool,
    pub utf_borrowed: bool,
}
impl SecondInput {
    pub const fn new() -> Self {
        Self { header: g::SecondString::absent(), units: [0; g::MAX_UTF16],
            bytes: [0; g::MAX_UTF8+1], token: [0; MAX_CALLS], class_token: [0; MAX_CALLS],
            live: false, class_live: false, chars_borrowed: false, utf_borrowed: false }
    }
    pub fn reset(&mut self) {
        self.header = g::SecondString::absent(); self.units.fill(0); self.bytes.fill(0);
        self.live = false; self.class_live = false; self.chars_borrowed = false; self.utf_borrowed = false;
    }
}

fn diagnostic(message: &[u8]) { unsafe { write(2, message.as_ptr(), message.len()); } }

/// Long strings are usually saved data or access tokens, so keep them private.
unsafe fn log_text(text: *const c_char) {
    if !text.is_null() && (0..=100).any(|i| *text.add(i) == 0) { super::diag_text(text); }
}
fn available(state: &State) -> bool {
    state.active_method.is_some_and(|id| matches!(state.plan.methods[id].signature, 30 | 31 | 35))
        && !state.strings.allocated && !state.failed
}

unsafe fn commit(state: &mut State, kind: usize, units: usize, bytes: usize) -> Handle {
    state.strings.kind = kind;
    state.strings.unit_len = units;
    state.strings.byte_len = bytes;
    state.strings.bytes[bytes] = 0;
    state.strings.allocated = true;
    state.strings.live = true;
    ptr::addr_of_mut!(state.strings.token[state.call]).cast()
}

pub(super) unsafe extern "system" fn new_string(env: *mut Env, units: *const u16, length: i32) -> Handle {
    let Some(state) = owner_state(env) else { return ptr::null_mut(); };
    if state.ready && !available(state) && (0..super::pool::LONGEST as i32 / 3).contains(&length) && (length == 0 || !units.is_null()) {
        let chars = if length == 0 { &[] } else { core::slice::from_raw_parts(units, length as usize) };
        if let Some(h) = super::pool::intern_units(chars) {
            log_text(h.cast());
            return h;
        }
    }
    if !available(state) || !(0..=g::MAX_UTF16 as i32).contains(&length) || (length != 0 && units.is_null()) {
        diagnostic(b"DDB JNI NewString refused: bounds or lifetime\n");
        state.failed = true; return ptr::null_mut();
    }
    let length = length as usize;
    if length != 0 { state.strings.units[..length].copy_from_slice(core::slice::from_raw_parts(units, length)); }
    let Some(bytes) = g::encode_mutf8(&state.strings.units[..length], &mut state.strings.bytes[..g::MAX_UTF8]) else {
        diagnostic(b"DDB JNI NewString refused: bounds or lifetime\n");
        state.failed = true; return ptr::null_mut();
    };
    commit(state, g::STRING_NEW_UTF16, length, bytes)
}

pub(super) unsafe extern "system" fn new_string_utf(env: *mut Env, bytes: *const c_char) -> Handle {
    log_text(bytes);
    for &v in super::DIAG_LITERALS {
        if !bytes.is_null() && super::equals(bytes, v) { return v.as_ptr() as Handle; }
    }
    if super::app::named(bytes) { return super::intern_ascii(bytes).unwrap_or(ptr::null_mut()); }
    let Some(state) = owner_state(env) else { return ptr::null_mut(); };
    if state.ready && !available(state) {
        if let Some(h) = super::intern_ascii(bytes) { return h; }
    }
    let receipt = (|| {
        if !available(state) || bytes.is_null() { return None; }
        let mut len = 0;
        loop {
            let byte = bytes.add(len).read() as u8;
            if byte == 0 { break; }
            if len == g::MAX_UTF8 { return None; }
            state.strings.bytes[len] = byte;
            len += 1;
        }
        let units = g::decode_mutf8(&state.strings.bytes[..len], &mut state.strings.units)?;
        Some(commit(state, g::STRING_NEW_UTF8, units, len))
    })();
    receipt.unwrap_or_else(|| {
        diagnostic(b"DDB JNI NewStringUTF refused: malformed modified UTF-8 or bounds\n");
        state.failed = true;
        ptr::null_mut()
    })
}

fn number(mut n: usize) -> bool {
    let mut out = [0u8; 20];
    let mut pos = out.len();
    loop {
        pos -= 1; out[pos] = b'0' + (n % 10) as u8; n /= 10;
        if n == 0 { break; }
    }
    emit(&out[pos..])
}

fn payload(units: &[u16], bytes: &[u8]) -> bool {
    if !g::representations_match(units, bytes) { return false; }
    const DIGITS: &[u8;16] = b"0123456789abcdef";
    let mut hex = [0u8; g::MAX_HEX+1];
    let length = units.len()*4;
    for (&unit, target) in units.iter().zip(hex[..length].chunks_exact_mut(4)) {
        for (byte, pair) in unit.to_be_bytes().iter().zip(target.chunks_exact_mut(2)) {
            pair[0] = DIGITS[(byte>>4) as usize]; pair[1] = DIGITS[(byte&15) as usize];
        }
    }
    hex[length] = b'\n';
    if !emit(&hex[..length+1]) { return false; }
    let length = bytes.len()*2;
    for (&byte, pair) in bytes.iter().zip(hex[..length].chunks_exact_mut(2)) {
        pair[0] = DIGITS[(byte>>4) as usize]; pair[1] = DIGITS[(byte&15) as usize];
    }
    hex[length] = b'\n';
    emit(&hex[..length+1])
}

pub(super) unsafe fn receipt(state: &mut State, reference: Handle, signature: usize) -> Option<()> {
    if state.failed || state.chars_borrowed || state.utf_borrowed || state.strings.chars_borrowed || state.strings.utf_borrowed {
        return None;
    }
    let (kind, utf16, utf8) = if reference.is_null() { (g::STRING_NULL, 0, 0) }
        else if state.argument_live && state.packet.kind == g::REF_STRING
                && reference == ptr::addr_of_mut!(state.argument_tokens[state.call]).cast() {
            (g::STRING_INPUT, state.packet.utf16, state.packet.utf8)
        } else if state.strings.live && reference == ptr::addr_of_mut!(state.strings.token[state.call]).cast() {
            (state.strings.kind, state.strings.unit_len, state.strings.byte_len)
        } else {
            diagnostic(b"DDB JNI String return refused: stale or wrong local reference\n");
            return None;
        };
    let receipt = g::StringReceipt { kind, utf16, utf8 };
    if !receipt.valid(signature, state.packet) || !emit(b"GENERAL_STRING_RESULT ")
        || !number(kind) || !emit(b" ") || !number(utf16) || !emit(b" ") || !number(utf8) || !emit(b"\n") {
        return None;
    }
    if matches!(kind, g::STRING_NEW_UTF16 | g::STRING_NEW_UTF8)
        && !payload(&state.strings.units[..utf16], &state.strings.bytes[..utf8]) { return None; }
    Some(())
}
