//! Installed general JNI Surface-call renderer. The caller has already
//! validated the exact managed Surface reference and its trusted snapshot.
//! No binary graphics commands are accepted outside this scoped call.
use std::{ffi::OsString, io::{self, BufReader, Read, Write}};

type AnyError = Box<dyn std::error::Error>;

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
    let header = super::graphics_transport::next_egl(
        header, expected, guest, replies, renderer, results, false,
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

/// One actual signed native Surface call, persistent EGL context/window, up
/// to three real presents. Each is independently compared with the native
/// buffer post. The caller retains them only after complete session teardown.
pub(super) fn render_surface(
    guest: &mut impl Read,
    replies: &mut impl Write,
    renderer_command: &[OsString],
    generation: u32,
    width: u32,
    height: u32,
    remaining: usize,
) -> Result<Vec<Vec<u8>>, AnyError> {
    if remaining == 0 || renderer_command.len() != 2 || generation == 0 || generation > i32::MAX as u32
        || !(1..=128).contains(&width) || !(1..=128).contains(&height) {
        return Err("unadmitted installed Surface renderer or geometry".into());
    }
    let geometry = [generation, width, height];
    let length = (width * height * 4) as usize;
    let mut args = renderer_command.to_vec();
    args.extend(geometry.map(|n| n.to_string().into()));
    let mut child = super::spawn(&args, None)?;
    let mut renderer = child.0.stdin.take().ok_or("installed renderer input")?;
    let mut results = BufReader::new(child.0.stdout.take().ok_or("installed renderer output")?);
    for expected in [1, 2, 3, 4, 5, 6] {
        request(guest, replies, &mut renderer, &mut results, expected, geometry)?;
    }

    let mut frames = Vec::new();
    loop {
        let mut header = [0u8; 24];
        guest.read_exact(&mut header)?;
        let header = super::graphics_transport::next_installed_present(
            header, !frames.is_empty(), guest, replies, &mut renderer, &mut results,
        )?;
        let op = words(&header)[0];
        if words(&header) != [op, 0, 0, 0, 0, 0]
            || (op == 10 && frames.len() >= remaining.min(3)) {
            return Err("installed EGL present/termination or budget invalid".into());
        }
        renderer.write_all(&header)?;
        let mut ack = [0u8; 4];
        results.read_exact(&mut ack)?;
        if ack != 1u32.to_le_bytes() { return Err("installed EGL present/termination refused".into()); }
        replies.write_all(&ack)?;
        if op == 11 { break; }

        let mut mesa = vec![0u8; length];
        results.read_exact(&mut mesa)?;
        replies.write_all(&mesa)?;
        replies.flush()?;

        // Every native window post must exactly match real Mesa pixels.
        let mut post = [0u8; 24];
        guest.read_exact(&mut post)?;
        if words(&post) != [14, generation, width, height, length as u32, 0] {
            return Err("installed ANativeWindow post disagrees with managed Surface receipt".into());
        }
        let mut posted = vec![0u8; length];
        guest.read_exact(&mut posted)?;
        if posted != mesa { return Err("installed native-window post does not match Mesa readback".into()); }
        replies.write_all(&1u32.to_le_bytes())?;
        replies.flush()?;
        frames.push(mesa);
    }
    drop(renderer);
    let mut extra = [0u8; 1];
    if results.read(&mut extra)? != 0 || !child.0.wait()?.success() {
        return Err("installed Surface renderer did not terminate cleanly".into());
    }
    eprintln!("DDB managed Surface generation {generation}: {width}x{height}, {} actual Mesa and ANativeWindow posts match", frames.len());
    Ok(frames)
}
