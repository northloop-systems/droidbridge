//! What goes to the Java side and comes from it: lines of text.
use super::super::read_name;
use core::fmt::{Arguments, Write};
use ddb_system::{Writer, OUTPUT};

pub(super) fn line(to: &mut [u8]) -> Option<&[u8]> { let length = read_name(to)?; to.get(..length) }
/// Send a line, all of it at once if it is short.
pub(super) fn say(line: Arguments) -> bool {
    let mut to = Writer::new(&OUTPUT);
    to.write_fmt(line).and_then(|()| to.write_str("\n")).is_ok() && to.flush()
}
/// Send a line of hexadecimal digits.
pub(super) fn hex(mut data: impl Iterator<Item = u8>) -> bool {
    let mut to = Writer::new(&OUTPUT);
    data.try_for_each(|byte| write!(to, "{byte:02x}")).and_then(|()| to.write_str("\n")).is_ok() && to.flush()
}
