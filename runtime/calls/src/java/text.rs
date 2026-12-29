//! Text as Android has it in JNI: UTF-8, but with a zero as two bytes.
use super::jni::{Env, Object};
use crate::link::jni::{NEW_STRING, STRING_LENGTH, STRING_REGION};
use std::char::{decode_utf16, REPLACEMENT_CHARACTER};

pub fn length(env: Env, text: Object) -> i64 {
    // SAFETY: It takes a string.
    i64::from(unsafe { env.plain(STRING_LENGTH, [text.0, 0, 0, 0]) } as i32)
}
/// Read a part of a string. The caller made sure that there is one.
pub fn read(env: Env, text: Object, start: i64, to: &mut [u16]) {
    // SAFETY: There is room for that many.
    unsafe { env.plain(STRING_REGION, [text.0, start as u64, to.len() as u64, to.as_mut_ptr().expose_provenance() as u64]); }
}
pub fn units(env: Env, text: Object) -> Vec<u16> {
    let mut all = vec![0; length(env, text) as usize];
    read(env, text, 0, &mut all);
    all
}
/// All of a string of Java's.
pub fn of(env: Env, text: Object) -> Vec<u8> { encode(&units(env, text)) }
pub fn new_of(env: Env, units: &[u16]) -> Object {
    // SAFETY: There are that many.
    Object(unsafe { env.plain(NEW_STRING, [units.as_ptr().expose_provenance() as u64, units.len() as u64, 0, 0]) })
}
pub fn new(env: Env, text: &[u8]) -> Object { new_of(env, &decode(text)) }

/// Half of a pair without the other one stays as it is, in three bytes.
pub fn encode(units: &[u16]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(units.len());
    for unit in decode_utf16(units.iter().copied()) {
        match unit {
            Ok('\0') => bytes.extend([0xc0, 0x80]),
            Ok(letter) => bytes.extend(letter.encode_utf8(&mut [0; 4]).bytes()),
            Err(half) => {
                let half = half.unpaired_surrogate();
                bytes.extend([0xe0 | (half >> 12) as u8, 0x80 | ((half >> 6) & 0x3f) as u8, 0x80 | (half & 0x3f) as u8]);
            }
        }
    }
    bytes
}
/// Takes what `encode` gives, and pairs of three bytes each. What is not text becomes a sign for that.
pub fn decode(bytes: &[u8]) -> Vec<u16> {
    let mut units = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some(&first) = rest.first() {
        let size = match first { 0..=0x7f => 1, 0xc0..=0xdf => 2, 0xe0..=0xef => 3, 0xf0..=0xf7 => 4, _ => 0 };
        let whole = (1..size).all(|i| rest.get(i).is_some_and(|byte| byte & 0xc0 == 0x80));
        if size == 0 || !whole {
            units.push(REPLACEMENT_CHARACTER as u16);
            rest = &rest[1..];
            continue;
        }
        let start = if size == 1 { first.into() } else { u32::from(first) & (0x7f >> size) };
        let value = rest[1..size].iter().fold(start, |value, byte| (value << 6) | u32::from(byte & 0x3f));
        match char::from_u32(value) {
            Some(letter) => units.extend(letter.encode_utf16(&mut [0; 2]).iter()),
            // Half of a pair
            None if value < 0x10000 => units.push(value as u16),
            None => units.push(REPLACEMENT_CHARACTER as u16),
        }
        rest = &rest[size..];
    }
    units
}
