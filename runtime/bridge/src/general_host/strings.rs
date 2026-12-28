//! Return an actual JVM String or the actual incoming JNI String reference.
//! Guest contents are private, bounded, and checked before JVM construction.
use super::{abi, Env, Handle, no_exception, read_line, string_data, g, Outcome};
use std::io::{BufRead, Read};
use std::ptr;

fn hex_line(reader: &mut impl BufRead, length: usize) -> Option<Vec<u8>> {
    if length > g::MAX_HEX { return None; }
    let mut bytes = Vec::with_capacity(length+1);
    (&mut *reader).take((length+1) as u64).read_until(b'\n', &mut bytes).ok()?;
    if bytes.pop()? != b'\n' || bytes.len() != length { return None; }
    Some(bytes)
}

unsafe fn new_string(env: *mut Env, receipt: g::StringReceipt, reader: &mut impl BufRead) -> Option<Handle> {
    let hex = hex_line(reader, receipt.utf16*4)?;
    let mut units = Vec::with_capacity(receipt.utf16);
    for pair in hex.chunks_exact(4) {
        units.push((u16::from(g::hex_byte(&pair[..2])?) << 8) | u16::from(g::hex_byte(&pair[2..])?));
    }
    let hex = hex_line(reader, receipt.utf8*2)?;
    let mut bytes = hex.chunks_exact(2).map(g::hex_byte).collect::<Option<Vec<u8>>>()?;
    if !g::representations_match(&units, &bytes) { return None; }
    let table = abi::table(env)?;
    if !no_exception(table, env) { return None; }
    let reference = match receipt.kind {
        g::STRING_NEW_UTF16 => table.new_string?(env, units.as_ptr(), units.len() as i32),
        g::STRING_NEW_UTF8 => {
            bytes.push(0);
            let reference = table.new_string_utf?(env, bytes.as_ptr().cast());
            bytes.pop();
            reference
        },
        _ => return None,
    };
    if reference.is_null() { return None; }
    // Check both actual VM representations of the returned object, not
    // a fabricated data-only substitute. JNI local ref belongs to caller.
    if !no_exception(table, env) || string_data(env, reference).as_ref() != Some(&(units, bytes)) {
        table.delete_local_ref?(env, reference);
        return None;
    }
    Some(reference)
}

pub(super) unsafe fn finish(
    env: *mut Env, signature: usize, packet: g::Call, input_ref: Option<Handle>, reader: &mut impl BufRead,
) -> Option<Outcome> {
    let line = read_line(reader).ok()?;
    let receipt = g::StringReceipt::parse(line.strip_prefix("GENERAL_STRING_RETURN ")?.as_bytes().split(|&b| b == b' '))?;
    if !receipt.valid(signature, packet) { return None; }
    let reference = match receipt.kind {
        g::STRING_NULL => ptr::null_mut(),
        g::STRING_INPUT => input_ref.filter(|r| !r.is_null())?,
        g::STRING_NEW_UTF16 | g::STRING_NEW_UTF8 => new_string(env, receipt, reader)?,
        _ => return None,
    };
    Some(Outcome::Reference(reference))
}
