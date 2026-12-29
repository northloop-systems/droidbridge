//! Arrays of numbers. The ARM64 side gets a copy, and what it makes of it comes back.
use super::{g, jni::{Jni, Object}, wire, Returned};
use std::io::BufRead;

fn digits(kind: usize) -> usize { if kind == g::REF_BYTE_ARRAY { 2 } else { 8 } }

pub(super) fn add(message: &mut String, kind: usize, numbers: &[i32]) {
    let mask = if kind == g::REF_BYTE_ARRAY { 0xff } else { u32::MAX };
    wire::add_values(message, digits(kind), numbers.iter().map(|&number| number as u32 & mask));
}
fn read(reader: &mut impl BufRead, kind: usize, length: usize) -> Option<Vec<i32>> {
    g::array_hex_len(kind, length)?;
    let values = wire::values(reader, length, digits(kind))?;
    // The bits of a byte with a sign.
    Some(values.into_iter().map(|value| if kind == g::REF_BYTE_ARRAY { i32::from(value as u8 as i8) } else { value as i32 }).collect())
}

pub(super) fn finish<'j>(jni: Jni<'j>, signature: usize, packet: g::Call, argument: Option<Object<'j>>, reader: &mut impl BufRead) -> Option<Returned<'j>> {
    let (input, output) = g::array_signature(signature)?;
    let line = wire::line(reader)?;
    let receipt = g::ArrayReceipt::parse(line.strip_prefix("GENERAL_ARRAY_RETURN ")?.as_bytes().split(|&b| b == b' '))?;
    if !receipt.valid(signature, packet) { return None; }
    let changed = if argument.is_some() { Some(read(reader, input, receipt.input_len)?) } else { None };
    let new = if matches!(receipt.kind, g::ARRAY_NEW_BYTE | g::ARRAY_NEW_INT) { Some(jni.new_numbers(output, &read(reader, output, receipt.result_len)?)?) } else { None };
    if let (Some(array), Some(numbers)) = (&argument, changed) { jni.set_numbers(array, input, &numbers)?; }
    Some(match receipt.kind {
        g::ARRAY_VOID => Returned::Number(0),
        g::ARRAY_INPUT => Returned::Object(argument),
        _ => Returned::Object(new),
    })
}
