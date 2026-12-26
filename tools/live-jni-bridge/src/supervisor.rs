//! Closed protocol for one authored signed-APK fixture; not a general JNI transport.

use std::{
    env, fs, io::{self, BufRead, BufReader, Read, Write},
    process::{Child, Command, Stdio},
    path::Path,
    ffi::OsString,
};

mod asset_pipes;
mod audio_transport;
mod session_transport;

struct Peer(Child);
impl Drop for Peer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn read(reader: &mut impl BufRead, expected: &str) -> io::Result<()> {
    let mut frame = String::new();
    (&mut *reader).take(80).read_line(&mut frame)?;
    if frame != expected {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "unexpected native fixture message"));
    }
    Ok(())
}

fn register_native(
    jr: &mut impl BufRead, jw: &mut impl Write,
    gr: &mut impl BufRead, gw: &mut impl Write, with_assets: bool,
) -> io::Result<()> {
    read(jr, "JVM_BOOTSTRAP\n")?;
    gw.write_all(if with_assets { b"2\n" } else { b"1\n" })?;
    read(gr, "GUEST_REGISTER nativeBridge (ILjava/lang/String;)I\n")?;
    jw.write_all(if with_assets { b"REGISTER_GO_ASSETS\n" } else { b"REGISTER_GO\n" })?;
    read(jr, "JVM_REGISTERED nativeBridge (ILjava/lang/String;)I\n")?;
    if with_assets { read(jr, "JVM_ASSET_REF_READY\n")?; }
    gw.write_all(b"1\n")?;
    if with_assets { read(gr, "GUEST_ASSET_REF_VERIFIED\n")?; }
    jw.write_all(b"REGISTER_ACK\n")
}

fn native_callbacks(
    jr: &mut impl BufRead, jw: &mut impl Write,
    gr: &mut impl BufRead, gw: &mut impl Write, ticket: i32,
) -> io::Result<()> {
    read(gr, "GET_VERSION\n")?;
    jw.write_all(b"GET_VERSION\n")?;
    read(jr, "JVM_VERSION 1376256\n")?;
    gw.write_all(b"1376256\n")?;

    read(gr, "GET_OBJECT_CLASS\n")?;
    jw.write_all(b"GET_OBJECT_CLASS\n")?;
    read(jr, "JVM_CLASS 1\n")?;
    gw.write_all(b"1\n")?;
    read(gr, "GET_METHOD_ID length ()I\n")?;
    jw.write_all(b"GET_METHOD_ID length ()I\n")?;
    read(jr, "JVM_METHOD 1\n")?;
    gw.write_all(b"1\n")?;
    read(gr, "CALL_INT_METHOD_A\n")?;
    jw.write_all(b"CALL_INT_METHOD_A\n")?;
    let length = 3 + (ticket & 1);
    read(jr, &format!("JVM_INT {length}\n"))?;
    writeln!(gw, "{length}")
}

fn spawn(argv: &[OsString], assets: Option<asset_pipes::Endpoints>) -> Result<Peer, Box<dyn std::error::Error>> {
    let (script, rest) = argv.split_first().ok_or("empty fixture command")?;
    let mut command = Command::new("bash");
    command.arg(script);
    if let Some(endpoints) = assets {
        endpoints.install(&mut command);
    }
    Ok(Peer(command.args(rest).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let with_assets = args.first().is_some_and(|arg| arg == "--asset-pipes");
    let args = &args[usize::from(with_assets)..];
    let endpoints = if with_assets {
        let (jvm, guest) = asset_pipes::take_inherited()?;
        (Some(jvm), Some(guest))
    } else {
        (None, None)
    };
    let separator = args.iter().position(|arg| arg == "--").ok_or("missing fixture command separator")?;
    let (java_args, right) = args.split_at(separator);
    let right = &right[1..];
    if let Some(mark) = right.iter().position(|arg| {
        arg == "--interaction-graphics" || arg == "--interaction-audio" || arg == "--interaction-audio-nack"
    }) {
        let (guest_args, host) = right.split_at(mark);
        if host.len() != 5 || host[3] != "--interaction" {
            return Err("interaction mode requires the authored graphics child and output".into());
        }
        let audio = if host[0] == "--interaction-graphics" {
            None
        } else {
            Some(audio_transport::AudioStream::capture(host[0] == "--interaction-audio-nack")?)
        };
        return session_transport::run(java_args, guest_args, &host[1..4], Path::new(&host[4]), audio, endpoints);
    }
    let marker = right.iter().position(|arg| arg == "--graphics" || arg == "--graphics-bad-draw");
    let (guest_args, graphics_args) = match marker {
        None => (right, None),
        Some(mark) => {
            let (g, h) = right.split_at(mark);
            if h.len() != 4 { return Err("graphics mode requires child script, executable and output".into()); }
            (g, Some((&h[1..3], &h[3], h[0] == "--graphics-bad-draw")))
        }
    };

    let mut jvm = spawn(java_args, endpoints.0)?;
    let mut guest = spawn(guest_args, endpoints.1)?;
    let mut jr = BufReader::new(jvm.0.stdout.take().ok_or("JVM output")?);
    let mut gr = BufReader::new(guest.0.stdout.take().ok_or("guest output")?);
    let mut jw = jvm.0.stdin.take().ok_or("JVM input")?;
    let mut gw = guest.0.stdin.take().ok_or("guest input")?;
    register_native(&mut jr, &mut jw, &mut gr, &mut gw, with_assets)?;
    read(&mut jr, "JVM_REQUEST 17\n")?;
    gw.write_all(b"17\n")?;
    native_callbacks(&mut jr, &mut jw, &mut gr, &mut gw, 17)?;
    let graphics_frame = if let Some((command, path, bad_draw)) = graphics_args {
        let mut host = spawn(command, None)?;
        let mut render_in = host.0.stdin.take().ok_or("graphics host input")?;
        let mut render_out = BufReader::new(host.0.stdout.take().ok_or("graphics host output")?);
        let mut frame = [0u8; 32 * 24 * 4];
        for expected in 1u32..=11 {
            let mut graphics = [0u8; 24];
            gr.read_exact(&mut graphics)?;
            if graphics[..4] != expected.to_le_bytes() {
                return Err("out-of-sequence guest EGL command".into());
            }
            if bad_draw && expected == 9 {
                // Negative control for the generated fixture only: require the real
                // host decoder to refuse a count=2 triangle without producing a frame.
                graphics[12..16].copy_from_slice(&2u32.to_le_bytes());
            }
            render_in.write_all(&graphics)?;
            let mut reply = [0u8; 4];
            render_out.read_exact(&mut reply)?;
            let expected_reply = if expected == 2 { 0x0105u32 } else { 1 };
            if reply != expected_reply.to_le_bytes() {
                return Err("unexpected renderer response".into());
            }
            if expected == 10 {
                render_out.read_exact(&mut frame)?;
            }
            gw.write_all(&reply)?;
        }
        drop(render_in);
        let mut extra = [0u8; 1];
        if render_out.read(&mut extra)? != 0 || !host.0.wait()?.success() {
            return Err("graphics host did not finish cleanly".into());
        }
        Some((path, frame))
    } else {
        None
    };

    read(&mut gr, "GUEST_RESULT 42\n")?;
    jw.write_all(b"RETURN 42\n")?;

    let mut frame = Vec::new();
    jr.take(4097).read_to_end(&mut frame)?;
    if frame.len() > 4096 || !guest.0.wait()?.success() || !jvm.0.wait()?.success() {
        return Err("native fixture failed or exceeded its frame limit".into());
    }
    eprintln!("DDB live JNI: registered AArch64 native and executed real JVM GetVersion 21 and String.length before result 42");
    if let Some((path, pixels)) = graphics_frame {
        let mut output = fs::OpenOptions::new().write(true).create_new(true).open(path)?;
        output.write_all(&pixels)?;
        eprintln!("DDB signed JNI fixture presented one actual GLES3 frame (3072 bytes)");
    }
    io::stdout().write_all(&frame)?;
    Ok(())
}
