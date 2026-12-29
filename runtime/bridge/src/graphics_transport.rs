//! Carries graphics commands from the app to the renderer. runtime/graphics/src/wire.rs has all commands.
use std::io::{self, Read, Write};

const LIMIT: usize = 16384;
const CREATE_SHADER: u32 = 20;
const SOURCE: u32 = 21;
const SHADER_LOG: u32 = 24;
const PROGRAM_LOG: u32 = 30;
const DATA: u32 = 35;
const ARRAYS: u32 = 42;

/// Relays drawing commands until the next command about the window.
pub(super) fn next(
    mut header: [u8; 24], expected: u32, close_allowed: bool,
    guest: &mut impl Read, replies: &mut impl Write,
    renderer: &mut impl Write, results: &mut impl Read,
) -> io::Result<[u8; 24]> {
    for _ in 0..=1024 {
        let op = u32::from_le_bytes(header[..4].try_into().unwrap());
        if op == expected || (expected == 10 && (op == 15 || close_allowed && op == 11)) {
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
        renderer.write_all(&header)?;
        renderer.write_all(&bytes)?;
        let mut reply = [0; 12];
        results.read_exact(&mut reply)?;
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

pub(super) fn words(header: &[u8; 24]) -> [u32; 6] {
    std::array::from_fn(|i| u32::from_le_bytes(header[i * 4..i * 4 + 4].try_into().unwrap()))
}

pub(super) fn request(
    guest: &mut impl Read,
    replies: &mut impl Write,
    renderer: &mut impl Write,
    results: &mut impl Read,
    expected: u32,
    geometry: [u32; 3],
) -> io::Result<()> {
    let mut header = [0u8; 24];
    guest.read_exact(&mut header)?;
    let header = next(
        header, expected, false, guest, replies, renderer, results,
    )?;
    let [generation, width, height] = geometry;
    let correct = if expected == 4 {
        [4, width, height, generation, 0, 0]
    } else {
        [expected, 0, 0, 0, 0, 0]
    };
    if words(&header) != correct {
        return Err(io::Error::other("installed EGL operation disagrees with managed Surface receipt"));
    }
    renderer.write_all(&header)?;
    let mut ack = [0u8; 4];
    results.read_exact(&mut ack)?;
    let expected_ack = if expected == 2 { 0x0105u32 } else { 1 };
    if ack != expected_ack.to_le_bytes() {
        return Err(io::Error::other("installed Surface renderer refused EGL operation"));
    }
    replies.write_all(&ack)
}
