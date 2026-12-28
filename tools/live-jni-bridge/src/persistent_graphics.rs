//! Explicit persistent installed Surface mode. A trusted boundary record
//! ends each scoped JNI call without killing a genuinely live Mesa context.
use super::{installed_graphics::{request, words}, graphics_transport::next_persistent_present, Peer};
use std::{ffi::OsString, io::{BufReader, Read, Write}, process::{ChildStdin, ChildStdout}};

type Error = Box<dyn std::error::Error>;
struct Live {
    geometry: [u32; 3],
    peer: Peer,
    writer: ChildStdin,
    reader: BufReader<ChildStdout>,
    presents: usize,
}

pub(super) struct PersistentGraphics {
    live: Option<Live>,
}

impl PersistentGraphics {
    pub(super) fn new() -> Self { Self { live: None } }
    pub(super) fn is_retired(&self) -> bool { self.live.is_none() }

    pub(super) fn call(&mut self, guest: &mut impl Read, replies: &mut impl Write,
        command: &[OsString], geometry: [u32; 3], remaining: usize) -> Result<Vec<Vec<u8>>, Error> {
        let [generation, width, height] = geometry;
        if command.len() != 2 || generation == 0 || generation > i32::MAX as u32
            || !(1..=2048).contains(&width) || !(1..=2048).contains(&height) {
            return Err("persistent Surface receipt out of bounds".into());
        }
        if self.live.as_ref().is_some_and(|live| live.geometry != geometry) {
            return Err("persistent Surface geometry or generation changed before explicit retirement".into());
        }
        // A new real window must actually initialize an EGL context in the
        // first admitted call. No pretend binding or synthetic rendering.
        if self.live.is_none() {
            let mut first = [0u8; 24];
            guest.read_exact(&mut first)?;
            if let [15, state @ 0..=1, g, w, h, 0] = words(&first) {
                if [g,w,h] != geometry { return Err("bad probe geometry".into()); }
                eprintln!("Probe: surface returned before EGL, disposition {state}");
                return Ok(Vec::new());
            }
            let guest = &mut (&first[..]).chain(&mut *guest);
            let mut args = command.to_vec();
            args.extend(geometry.map(|n| n.to_string().into()));
            let mut peer = super::spawn(&args, None)?;
            let mut writer = peer.0.stdin.take().ok_or("persistent renderer input")?;
            let mut reader = BufReader::new(peer.0.stdout.take().ok_or("persistent renderer output")?);
            for op in [1, 2, 3, 4, 5, 6] {
                request(guest, replies, &mut writer, &mut reader, op, geometry)?;
            }
            self.live = Some(Live { geometry, peer, writer, reader, presents: 0 });
        }
        let mut frames = Vec::new();
        let length = (width * height * 4) as usize;
        loop {
            let live = self.live.as_mut().ok_or("persistent renderer missing")?;
            let mut header = [0u8; 24];
            guest.read_exact(&mut header)?;
            let header = next_persistent_present(header, live.presents != 0,
                guest, replies, &mut live.writer, &mut live.reader)?;
            let op = words(&header)[0];
            if op == 15 {
                if words(&header) != [15, 0, generation, width, height, 0] {
                    return Err("persistent Surface retained boundary disagrees with active EGL context".into());
                }
                return Ok(frames);
            }
            if words(&header) != [op, 0, 0, 0, 0, 0]
                || (op == 10 && (frames.len() >= remaining || live.presents >= 3)) {
                return Err("persistent EGL present or budget invalid".into());
            }
            live.writer.write_all(&header)?;
            let mut ack = [0u8; 4];
            live.reader.read_exact(&mut ack)?;
            if ack != 1u32.to_le_bytes() { return Err("persistent EGL operation refused".into()); }
            replies.write_all(&ack)?;
            replies.flush()?;
            if op == 11 {
                let Live { mut peer, writer, mut reader, .. } = self.live.take().expect("active renderer");
                drop(writer);
                let mut extra = [0u8; 1];
                if reader.read(&mut extra)? != 0 || !peer.0.wait()?.success() {
                    return Err("persistent Mesa context failed clean retirement".into());
                }
                let mut boundary = [0u8; 24];
                guest.read_exact(&mut boundary)?;
                if words(&boundary) != [15, 1, generation, width, height, 0] {
                    return Err("persistent Surface explicit EGL termination did not release all window references".into());
                }
                eprintln!("DDB persistent managed Surface generation {generation}: {width}x{height} retired");
                return Ok(frames);
            }

            let mut mesa = vec![0u8; length];
            live.reader.read_exact(&mut mesa)?;
            replies.write_all(&mesa)?;
            replies.flush()?;
            let mut post = [0u8; 24];
            guest.read_exact(&mut post)?;
            if words(&post) != [14, generation, width, height, length as u32, 0] {
                return Err("persistent ANativeWindow post disagrees with actual managed Surface".into());
            }
            let mut posted = vec![0u8; length];
            guest.read_exact(&mut posted)?;
            if posted != mesa { return Err("persistent native-window post does not match Mesa readback".into()); }
            replies.write_all(&1u32.to_le_bytes())?;
            replies.flush()?;
            live.presents += 1;
            frames.push(mesa);
            eprintln!("DDB persistent managed Surface generation {generation}: {width}x{height} actual Mesa and ANativeWindow post match");
        }
    }
}
