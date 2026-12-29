//! Texts. Both of Java's forms go over the wire, and must agree.
use super::{g, jni::{Jni, Object, Text}, wire, Returned};
use std::io::BufRead;

pub(super) fn add(message: &mut String, (units, bytes): &Text) {
    wire::add_values(message, 4, units.iter().map(|&unit| unit.into()));
    wire::add_values(message, 2, bytes.iter().map(|&byte| byte.into()));
}

pub(super) fn finish<'j>(jni: Jni<'j>, signature: usize, packet: g::Call, argument: Option<Object<'j>>, reader: &mut impl BufRead) -> Option<Returned<'j>> {
    let line = wire::line(reader)?;
    let receipt = g::StringReceipt::parse(line.strip_prefix("GENERAL_STRING_RETURN ")?.as_bytes().split(|&b| b == b' '))?;
    if !receipt.valid(signature, packet) { return None; }
    Some(Returned::Object(match receipt.kind {
        g::STRING_NULL => None,
        g::STRING_INPUT => argument,
        _ => {
            let units = wire::values(reader, receipt.utf16, 4)?.into_iter().map(|unit| unit as u16).collect::<Vec<_>>();
            let bytes = wire::values(reader, receipt.utf8, 2)?.into_iter().map(|byte| byte as u8).collect::<Vec<_>>();
            if !g::representations_match(&units, &bytes) { return None; }
            Some(jni.new_text(&(units, bytes), receipt.kind == g::STRING_NEW_UTF8)?)
        }
    }))
}
