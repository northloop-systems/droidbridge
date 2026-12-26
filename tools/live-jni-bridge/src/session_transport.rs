//! Bounded package-backed interaction transport for the authored regression.
//! The lifecycle/state adapter is independent of the selected JVM and graphics backend.

use std::{
    ffi::OsString,
    fs,
    io::{self, BufReader, Read, Write},
    path::Path,
};
use ddb_runtime_session::{Event, Phase, RuntimeSession, Surface, Touch};
use super::{Peer, asset_pipes::Endpoints, audio_transport::{AudioStream, next_record}, read, spawn, native_callbacks, register_native, scalar_before_event};

type AnyError = Box<dyn std::error::Error>;
const INIT: &[u32] = &[1, 2, 3, 4, 5, 6];
const FRAME: &[u32] = &[7, 8, 12, 9, 10];
const RESIZE: &[u32] = &[13, 7, 8, 12, 9, 10];

struct Step {
    ticket: i32,
    event: Event,
    operations: &'static [u32],
}
const STEPS: &[Step] = &[
    Step { ticket: 17, event: Event::Create, operations: INIT },
    Step { ticket: 18, event: Event::Resume, operations: FRAME },
    Step { ticket: 100_812, event: Event::Touch(Touch::Down { x: 8, y: 12 }), operations: FRAME },
    Step { ticket: 122_409, event: Event::Touch(Touch::Move { x: 24, y: 9 }), operations: FRAME },
    Step { ticket: 112_409, event: Event::Touch(Touch::Up { x: 24, y: 9 }), operations: &[] },
    Step { ticket: 19, event: Event::Pause, operations: &[] },
    Step { ticket: 20, event: Event::Resume, operations: &[] },
    Step { ticket: 1_004_030, event: Event::SurfaceChanged(Surface { width: 40, height: 30 }), operations: RESIZE },
    Step { ticket: 19, event: Event::Pause, operations: &[] },
    Step { ticket: 22, event: Event::Destroy, operations: &[11] },
];

struct Streams {
    child: Peer,
    reader: BufReader<std::process::ChildStdout>,
    writer: std::process::ChildStdin,
}

impl Streams {
    fn start(command: &[OsString], endpoints: Option<Endpoints>) -> Result<Self, AnyError> {
        let mut child = spawn(command, endpoints)?;
        let reader = BufReader::new(child.0.stdout.take().ok_or("session child output")?);
        let writer = child.0.stdin.take().ok_or("session child input")?;
        Ok(Self { child, reader, writer })
    }

    fn finish(self, exact_eof: bool) -> Result<(), AnyError> {
        let Self { mut child, mut reader, writer } = self;
        drop(writer);
        let mut extra = [0];
        if (exact_eof && reader.read(&mut extra)? != 0) || !child.0.wait()?.success() {
            return Err("session child did not finish cleanly".into());
        }
        Ok(())
    }
}

fn exact_input(payload: &[u8; 24], event: u32) -> Result<(), AnyError> {
    if payload[..4] != event.to_le_bytes() {
        return Err("unexpected graphics operation for lifecycle stage".into());
    }
    Ok(())
}

pub(super) fn run(
    java: &[OsString], guest: &[OsString], graphics: &[OsString], frames_out: &Path,
    mut audio: Option<AudioStream>, endpoints: (Option<Endpoints>, Option<Endpoints>),
) -> Result<(), AnyError> {
    let with_assets = endpoints.0.is_some();
    let mut jvm = Streams::start(java, endpoints.0)?;
    let mut guest = Streams::start(guest, endpoints.1)?;
    let mut renderer = Streams::start(graphics, None)?;
    let mut session = RuntimeSession::default();
    let mut frames = Vec::with_capacity(4);

    let mask = register_native(&mut jvm.reader, &mut jvm.writer, &mut guest.reader, &mut guest.writer, with_assets)?;
    for Step { ticket, event, operations } in STEPS {
        scalar_before_event(&mut jvm.reader, &mut jvm.writer, &mut guest.reader, &mut guest.writer, mask, *ticket)?;
        session.apply(*event).map_err(|e| format!("managed lifecycle transition rejected: {e:?}"))?;
        if *event == Event::Create {
            let surface = Surface { width: 32, height: 24 };
            session.apply(Event::SurfaceChanged(surface))
                .map_err(|e| format!("initial managed surface rejected: {e:?}"))?;
        }
        if *event == Event::Pause {
            let ignored = Event::Touch(Touch::Down { x: 2, y: 2 });
            if session.apply(ignored).is_ok() { return Err("paused session accepted input".into()); }
        }

        writeln!(guest.writer, "{ticket}")?;
        native_callbacks(
            &mut jvm.reader, &mut jvm.writer, &mut guest.reader, &mut guest.writer, *ticket,
        )?;

        for &expected in *operations {
            let mut request = [0u8; 24];
            request[..4].copy_from_slice(&next_record(
                &mut guest.reader, &mut guest.writer, audio.as_mut(), session.phase() == Phase::Running,
            )?);
            guest.reader.read_exact(&mut request[4..])?;
            exact_input(&request, expected)?;
            renderer.writer.write_all(&request)?;
            let mut reply = [0u8; 4];
            renderer.reader.read_exact(&mut reply)?;
            let expected_reply = if expected == 2 { 0x0105u32 } else { 1 };
            if reply != expected_reply.to_le_bytes() {
                return Err("graphics backend refused session operation".into());
            }
            if expected == 10 {
                let size = session.surface().ok_or("presentation needs an active surface")?;
                let bytes = usize::from(size.width) * usize::from(size.height) * 4;
                if session.phase() != Phase::Running || frames.len() == 4 || !(1..=4800).contains(&bytes) {
                    return Err("invalid presentation state".into());
                }
                let mut pixels = vec![0u8; bytes];
                renderer.reader.read_exact(&mut pixels)?;
                frames.push(pixels);
            }
            guest.writer.write_all(&reply)?;
        }
        let marker = next_record(
            &mut guest.reader, &mut guest.writer, audio.as_mut(), session.phase() == Phase::Running,
        )?;
        let mut result = marker.as_slice().chain(&mut guest.reader);
        read(&mut result, "GUEST_RESULT 42\n")?;
        jvm.writer.write_all(b"RETURN 42\n")?;
    }

    let mut canvas = Vec::new();
    (&mut jvm.reader).take(4097).read_to_end(&mut canvas)?;
    if canvas.len() > 4096 || frames.len() != 4 || session.phase() != Phase::Destroyed {
        return Err("session did not finish with four retained graphics frames".into());
    }
    guest.finish(true)?;
    renderer.finish(true)?;
    jvm.finish(true)?;
    if audio.as_ref().is_some_and(|capture| capture.frames() != 960) {
        return Err("authored OpenSL session did not deliver its declared PCM frames".into());
    }
    if let Some(capture) = audio {
        let path = frames_out.with_file_name("session-audio.wav");
        let mut output = fs::OpenOptions::new().write(true).create_new(true).open(path)?;
        capture.write_wav(&mut output)?;
        eprintln!("DDB persistent shared session captured 960 real guest PCM frames; no audio device");
    }
    fs::create_dir(frames_out)?;
    for (i, frame) in frames.iter().enumerate() {
        fs::write(frames_out.join(format!("frame-{}.rgba", i + 1)), frame)?;
    }
    eprintln!("DDB persistent package session: 10 registered Activity calls with real Java object callbacks, pause input rejected, 4 GLES presents, surface replaced, Activity destroyed");
    io::stdout().write_all(&canvas)?;
    Ok(())
}
