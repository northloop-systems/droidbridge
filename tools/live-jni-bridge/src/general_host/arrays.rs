//! JNI primitive array transport. No JVM pointer or unvalidated array
//! contents may escape the scoped host native call.
use super::{abi, Env, Handle, LocalRef, no_exception, read_line, g, Outcome};
use std::io::{BufRead, Read, Write};
use std::ptr;

pub(super) unsafe fn input(env: *mut Env, reference: Handle, kind: usize) -> Option<Vec<i32>> {
    let table = abi::table(env)?;
    let actual = table.get_object_class?(env, reference);
    if actual.is_null() { return None; }
    let actual = LocalRef { table, env, reference: actual };
    let class = match kind { g::REF_BYTE_ARRAY => b"[B\0", g::REF_INT_ARRAY => b"[I\0", _ => return None };
    let expected = table.find_class?(env, class.as_ptr().cast());
    if expected.is_null() { return None; }
    let expected = LocalRef { table, env, reference: expected };
    if !no_exception(table, env) || table.is_same_object?(env, actual.reference, expected.reference) == 0 { return None; }
    let length = usize::try_from(table.get_array_length?(env, reference)).ok()?;
    g::array_hex_len(kind, length)?;
    if !no_exception(table, env) { return None; }
    let data = match kind {
        g::REF_BYTE_ARRAY => {
            let mut values = vec![0i8; length];
            if length > 0 { table.get_byte_array_region?(env, reference, 0, length as i32, values.as_mut_ptr()); }
            values.into_iter().map(i32::from).collect()
        },
        g::REF_INT_ARRAY => {
            let mut values = vec![0i32; length];
            if length > 0 { table.get_int_array_region?(env, reference, 0, length as i32, values.as_mut_ptr()); }
            values
        },
        _ => return None,
    };
    no_exception(table, env).then_some(data)
}

pub(super) fn write_payload(writer: &mut impl Write, kind: usize, values: &[i32]) -> Option<()> {
    g::array_hex_len(kind, values.len())?;
    for &value in values {
        if kind == g::REF_BYTE_ARRAY { write!(writer, "{:02x}", i8::try_from(value).ok()? as u8).ok()?; }
        else { write!(writer, "{:08x}", value as u32).ok()?; }
    }
    writer.write_all(b"\n").ok()
}

fn read_payload(reader: &mut impl BufRead, kind: usize, length: usize) -> Option<Vec<i32>> {
    let expected = g::array_hex_len(kind, length)?;
    let mut hex = Vec::with_capacity(expected + 1);
    (&mut *reader).take((expected + 1) as u64).read_until(b'\n', &mut hex).ok()?;
    if hex.pop()? != b'\n' || hex.len() != expected { return None; }
    let step = if kind == g::REF_BYTE_ARRAY { 2 } else { 8 };
    hex.chunks_exact(step).map(|pair| g::array_value(kind, pair)).collect()
}

unsafe fn set(env: *mut Env, reference: Handle, kind: usize, data: &[i32]) -> Option<()> {
    let table = abi::table(env)?;
    if !no_exception(table, env) { return None; }
    let len = i32::try_from(data.len()).ok()?;
    if table.get_array_length?(env, reference) != len || !no_exception(table, env) { return None; }
    if len == 0 { return Some(()); }
    if kind == g::REF_BYTE_ARRAY {
        let values: Vec<i8> = data.iter().map(|&value| i8::try_from(value).ok()).collect::<Option<_>>()?;
        table.set_byte_array_region?(env, reference, 0, len, values.as_ptr());
    } else if kind == g::REF_INT_ARRAY {
        table.set_int_array_region?(env, reference, 0, len, data.as_ptr());
    } else { return None; }
    no_exception(table, env).then_some(())
}

unsafe fn new(env: *mut Env, kind: usize, values: &[i32]) -> Option<Handle> {
    let table = abi::table(env)?;
    let len = i32::try_from(values.len()).ok()?;
    let reference = match kind {
        g::REF_BYTE_ARRAY => table.new_byte_array?(env, len),
        g::REF_INT_ARRAY => table.new_int_array?(env, len),
        _ => return None,
    };
    if reference.is_null() { return None; }
    if set(env, reference, kind, values).is_none() {
        table.delete_local_ref?(env, reference);
        return None;
    }
    // This actual JNI local reference is returned to the same JVM native
    // caller; it is not deleted inside this native frame.
    Some(reference)
}

pub(super) unsafe fn finish(
    env: *mut Env, signature: usize, packet: g::Call, input_ref: Option<Handle>, reader: &mut impl BufRead,
) -> Option<Outcome> {
    let (input, output) = g::array_signature(signature)?;
    let line = read_line(reader).ok()?;
    let fields = line.strip_prefix("GENERAL_ARRAY_RETURN ")?.as_bytes().split(|&b| b == b' ');
    let receipt = g::ArrayReceipt::parse(fields)?;
    if !receipt.valid(signature, packet) { return None; }
    let writeback = if input != 0 && packet.kind == input {
        Some(read_payload(reader, input, receipt.input_len)?)
    } else { None };
    let result = match receipt.kind {
        g::ARRAY_VOID => Outcome::Scalar(0),
        g::ARRAY_NULL => Outcome::Reference(ptr::null_mut()),
        g::ARRAY_INPUT => Outcome::Reference(input_ref.filter(|r| !r.is_null())?),
        g::ARRAY_NEW_BYTE | g::ARRAY_NEW_INT => {
            let values = read_payload(reader, output, receipt.result_len)?;
            Outcome::Reference(new(env, output, &values)?)
        },
        _ => return None,
    };
    if let Some(values) = writeback {
        set(env, input_ref.filter(|r| !r.is_null())?, input, &values)?;
    }
    Some(result)
}
