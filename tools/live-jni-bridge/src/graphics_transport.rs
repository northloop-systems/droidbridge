// Relay only bounded GLES records between EGL lifecycle markers. JNI and
// audio remain on their existing protocols.
use std::io::{self, Read, Write};
#[allow(dead_code)]
#[path = "../../gles-probe/src/wire.rs"]
mod wire;
use wire::*;

pub fn next_egl(
    mut header: [u8; 24],
    expected: u32,
    guest: &mut impl Read,
    replies: &mut impl Write,
    renderer: &mut impl Write,
    results: &mut impl Read,
    bad_draw: bool,
) -> io::Result<[u8; 24]> {
    for _ in 0..=1024 {
        let op = u32::from_le_bytes(header[..4].try_into().unwrap());
        if op == expected {
            return Ok(header);
        }
        if !matches!(expected, 10 | 11) || !(CREATE_SHADER..=ARRAYS).contains(&op) {
            return Err(io::Error::other("out-of-sequence guest EGL command"));
        }
        let n = u32::from_le_bytes(header[20..].try_into().unwrap()) as usize;
        if n > LIMIT || (n != 0 && !matches!(op, DATA | SOURCE)) {
            return Err(io::Error::other("invalid graphics upload"));
        }
        let mut bytes = vec![0; n];
        guest.read_exact(&mut bytes)?;
        // Corrupt the real indexed draw, leaving the app's negative tests intact.
        let corrupt = bad_draw && op == DRAW && header[8..12] == 6u32.to_le_bytes();
        if corrupt {
            header[8..12].copy_from_slice(&u32::MAX.to_le_bytes())
        }
        renderer.write_all(&header)?;
        renderer.write_all(&bytes)?;
        let mut reply = [0; 12];
        results.read_exact(&mut reply)?;
        if corrupt {
            if reply[..4] == VALUE.to_le_bytes() {
                return Err(io::Error::other("unsupported draw arguments"));
            }
            return Err(io::Error::other(
                "negative count did not return GL_INVALID_VALUE",
            ));
        }
        let len = u32::from_le_bytes(reply[8..].try_into().unwrap()) as usize;
        if len > LIMIT || (len != 0 && !matches!(op, SHADER_LOG | PROGRAM_LOG)) {
            return Err(io::Error::other("invalid graphics reply"));
        }
        bytes.resize(len, 0);
        results.read_exact(&mut bytes)?;
        replies.write_all(&reply)?;
        replies.write_all(&bytes)?;
        guest.read_exact(&mut header)?;
    }
    Err(io::Error::other("too many GLES requests"))
}
