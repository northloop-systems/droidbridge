//! How this side talks with the supervisor: in lines, with contents as hexadecimal digits.
use super::g;
use std::{fmt::Write as _, io::{BufRead, Read, Write}};

/// A line without contents, which is always short.
pub(crate) fn line(reader: &mut impl BufRead) -> Option<String> {
    let mut line = String::new();
    reader.take(80).read_line(&mut line).ok()?;
    line.strip_suffix('\n').map(Into::into)
}
pub(crate) fn hears(reader: &mut impl BufRead, text: &str) -> Option<()> { (line(reader)? == text).then_some(()) }
pub(crate) fn say(writer: &mut impl Write, text: &str) -> Option<()> {
    writer.write_all(text.as_bytes()).ok()?;
    writer.flush().ok()
}

/// A line of values with so many digits each.
pub(super) fn values(reader: &mut impl BufRead, count: usize, digits: usize) -> Option<Vec<u32>> {
    let length = count * digits;
    let mut hex = Vec::with_capacity(length + 1);
    reader.take(length as u64 + 1).read_until(b'\n', &mut hex).ok()?;
    if hex.pop()? != b'\n' || hex.len() != length { return None; }
    hex.chunks_exact(digits).map(|value| value.iter().try_fold(0, |all, &digit| Some(all << 4 | u32::from(g::hex_value(digit)?)))).collect()
}
pub(super) fn add_values(message: &mut String, digits: usize, values: impl IntoIterator<Item = u32>) {
    // Writing to a String cannot fail.
    for value in values { let _ = write!(message, "{value:0digits$x}"); }
    message.push('\n');
}
