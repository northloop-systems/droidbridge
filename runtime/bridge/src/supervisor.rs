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
mod general_supervisor;
mod installed_graphics;
mod persistent_graphics;
mod graphics_transport;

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
    gr: &mut impl BufRead, gw: &mut impl Write, with_assets: bool, installed: bool,
) -> io::Result<u8> {
    let mut bootstrap = String::new();
    (&mut *jr).take(520).read_line(&mut bootstrap)?;
    let parts: Vec<_> = bootstrap.strip_suffix('\n').unwrap_or("").split(' ').collect();
    let ["JVM_BOOTSTRAP", class, declarations] = parts.as_slice() else {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid JNI bootstrap declaration"));
    };
    let fields: Vec<_> = declarations.split(',').collect();
    if !ddb_fixture_jni::valid_class(class.as_bytes()) || fields.len() != ddb_fixture_jni::MAX_RECORDS
        || (fields[0] == "-") != installed || fields.iter().all(|&name| name == "-") || fields.iter().any(|name| *name != "-" &&
            (!ddb_fixture_jni::valid_identifier(name.as_bytes()) || fields.iter().filter(|other| *other == name).count() != 1)) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "unsupported JNI declaration"));
    }
    let mut mask = 0u8;
    gw.write_all(if installed { b"3\n" } else if with_assets { b"2\n" } else { b"1\n" })?;
    writeln!(gw, "{class}")?;
    for (slot, name) in fields.iter().enumerate() {
        writeln!(gw, "{name}")?;
        if *name != "-" { mask |= 1 << slot; }
    }
    read(gr, "GUEST_REGISTER\n").map_err(|_| io::Error::new(
        io::ErrorKind::InvalidData, "guest JNI registration not accepted",
    ))?;
    jw.write_all(if with_assets { b"REGISTER_GO_ASSETS\n" } else { b"REGISTER_GO\n" })?;
    read(jr, "JVM_REGISTERED\n")?;
    if with_assets { read(jr, "JVM_ASSET_REF_READY\n")?; }
    gw.write_all(b"1\n")?;
    if with_assets { read(gr, "GUEST_ASSET_REF_VERIFIED\n")?; }
    if installed { read(gr, "INSTALLED_READY\n")?; }
    jw.write_all(b"REGISTER_ACK\n")?;
    for (slot, name) in fields.iter().enumerate() {
        if *name != "-" {
            let sig = ddb_fixture_jni::DESCRIPTORS[slot];
            eprintln!("DDB admitted JNI binding: {class}.{name} {}", std::str::from_utf8(&sig[..sig.len()-1]).expect("fixed ASCII descriptor"));
        }
    }
    Ok(mask)
}

/// Route scalar calls by validated descriptor slot until the authored frame
/// event begins. Actual results from ARM64 are returned unchanged to HotSpot.
fn scalar_before_event(
    jr: &mut impl BufRead, jw: &mut impl Write,
    gr: &mut impl BufRead, gw: &mut impl Write, mask: u8, ticket: i32,
) -> io::Result<()> {
    for _ in 0..64 {
        let mut line = String::new();
        (&mut *jr).take(80).read_line(&mut line)?;
        if line == format!("JVM_REQUEST {ticket}\n") { return Ok(()); }
        scalar_call(&line, jw, gr, gw, mask)?;
    }
    Err(io::Error::new(io::ErrorKind::InvalidData, "scalar call limit exceeded"))
}

fn scalar_call(
    line: &str, jw: &mut impl Write, gr: &mut impl BufRead, gw: &mut impl Write,
    mask: u8,
) -> io::Result<()> {
    let parts: Vec<_> = line.strip_suffix('\n').unwrap_or("").split(' ').collect();
    let ["JVM_SCALAR", slot, value] = parts.as_slice() else {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid native call"));
    };
    let slot = slot.parse::<usize>().ok().filter(|s| (1..ddb_fixture_jni::MAX_RECORDS).contains(s) && mask & (1 << s) != 0);
    let value = value.parse::<i32>().ok();
    let (Some(slot), Some(value)) = (slot, value) else {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "unadmitted scalar declaration"));
    };
    if slot != 2 && value != 0 { return Err(io::Error::new(io::ErrorKind::InvalidData, "unexpected scalar argument")); }
    writeln!(gw, "S {slot} {value}")?;
    let mut reply = String::new();
    (&mut *gr).take(80).read_line(&mut reply)?;
    let result = reply.strip_suffix('\n').and_then(|line| line.strip_prefix("SCALAR_RESULT "))
        .and_then(|value| value.parse::<i32>().ok()).filter(|result| slot != 3 || *result == 0)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid scalar result"))?;
    writeln!(jw, "SCALAR_RETURN {result}")?;
    Ok(())
}

/// Direct admitted package startup: actual app determines native call order
/// and draws its own supported Canvas output. No fixture frame oracle.
fn installed_native(
    java_args: &[OsString], guest_args: &[OsString],
    endpoints: (Option<asset_pipes::Endpoints>, Option<asset_pipes::Endpoints>),
) -> Result<(), Box<dyn std::error::Error>> {
    let (jvm_assets, unused_native_assets) = endpoints;
    if jvm_assets.is_none() { return Err("installed native launch requires admitted Java asset service".into()); }
    // Installed scalar ABI has no AAsset access. Do not expose native asset
    // pipe endpoints to this process.
    drop(unused_native_assets);
    let mut jvm = spawn(java_args, jvm_assets)?;
    let mut guest = spawn(guest_args, None)?;
    let mut jr = BufReader::new(jvm.0.stdout.take().ok_or("JVM output")?);
    let mut gr = BufReader::new(guest.0.stdout.take().ok_or("guest output")?);
    let mut jw = jvm.0.stdin.take().ok_or("JVM input")?;
    let mut gw = guest.0.stdin.take().ok_or("guest input")?;
    let mask = register_native(&mut jr, &mut jw, &mut gr, &mut gw, false, true)?;
    for count in 0..=128 {
        let mut line = String::new();
        (&mut jr).take(80).read_line(&mut line)?;
        if line == "JVM_DONE\n" {
            if count == 0 { return Err("no installed native call executed".into()); }
            gw.write_all(b"END\n")?;
            read(&mut gr, "INSTALLED_END\n")?;
            drop(gw);
            let mut extra = [0u8; 1];
            if gr.read(&mut extra)? != 0 || !guest.0.wait()?.success() {
                return Err("installed ARM64 process did not finish cleanly".into());
            }
            jw.write_all(b"INSTALLED_ACK\n")?;
            drop(jw);
            let mut frame = Vec::new();
            jr.take(4097).read_to_end(&mut frame)?;
            if frame.is_empty() || frame.len() > 4096 || !jvm.0.wait()?.success() {
                return Err("installed JVM did not complete bounded managed frame".into());
            }
            eprintln!("DDB installed native session: {count} completed ARM64 calls; managed Canvas output");
            io::stdout().write_all(&frame)?;
            return Ok(());
        }
        if count == 128 { return Err("installed native call limit exceeded".into()); }
        scalar_call(&line, &mut jw, &mut gr, &mut gw, mask)?;
    }
    unreachable!()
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
    spawn_services(argv, assets, None, None)
}

fn spawn_services(argv: &[OsString], assets: Option<asset_pipes::Endpoints>, audio: Option<asset_pipes::Endpoints>, graphics: Option<asset_pipes::Endpoints>) -> Result<Peer, Box<dyn std::error::Error>> {
    let (program, rest) = argv.split_first().ok_or("empty fixture command")?;
    // The developer tools pass scripts; the launcher passes programs.
    let mut command = Command::new(if Path::new(program).extension().is_some_and(|e| e == "sh") { "bash".as_ref() } else { program.as_os_str() });
    if command.get_program() == "bash" { command.arg(program); }
    if let Some(endpoints) = assets {
        endpoints.install(&mut command);
    }
    if let Some(endpoints) = audio { endpoints.install_at(&mut command, 5, 6); }
    if let Some(endpoints) = graphics { endpoints.install_at(&mut command, 7, 8); }
    Ok(Peer(command.args(rest).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let with_assets = args.first().is_some_and(|arg| arg == "--asset-pipes");
    let args = &args[usize::from(with_assets)..];
    let installed = args.first().is_some_and(|arg| arg == "--installed-native");
    let general = args.first().is_some_and(|arg| arg == "--installed-general");
    let persistent = args.first().is_some_and(|arg| arg == "--installed-general-surface-persistent" || arg == "--installed-general-combined-persistent" || arg == "--installed-general-combined-persistent-callbacks");
    let surface = persistent || args.first().is_some_and(|arg| arg == "--installed-general-surface");
    let native_assets = args.first().is_some_and(|arg| arg == "--installed-general-assets");
    let audio = args.first().is_some_and(|arg| arg == "--installed-general-audio");
    let threads = args.first().is_some_and(|arg| arg == "--installed-general-threads");
    let callbacks = args.first().is_some_and(|arg| arg == "--installed-general-callbacks" || arg == "--installed-general-combined-persistent-callbacks");
    let combined = args.first().is_some_and(|arg| arg == "--installed-general-combined" || arg == "--installed-general-combined-persistent" || arg == "--installed-general-combined-persistent-callbacks");
    let args = &args[usize::from(installed || general || surface || native_assets || audio || combined || threads || callbacks)..];
    let endpoints = if with_assets {
        let (jvm, guest) = asset_pipes::take_inherited()?;
        (Some(jvm), Some(guest))
    } else {
        (None, None)
    };
    let separator = args.iter().position(|arg| arg == "--").ok_or("missing fixture command separator")?;
    let (java_args, right) = args.split_at(separator);
    let right = &right[1..];
    if combined {
        let marker = right.iter().position(|arg| arg == "--installed-graphics").ok_or("missing installed renderer")?;
        let (guest, services) = right.split_at(marker);
        if services.len() != 6 || services[4] != "--installed-audio" || guest.is_empty() { return Err("invalid combined service command".into()); }
        let graphics = general_supervisor::SurfaceGraphics { command: &services[1..3], output: Path::new(&services[3]), persistent };
        return general_supervisor::run(java_args, guest, endpoints, Some(graphics), true, Some(Path::new(&services[5])), false, callbacks);
    }
    if surface {
        let marker = right.iter().position(|arg| arg == "--installed-graphics").ok_or("missing installed renderer")?;
        let (guest, graphics) = right.split_at(marker);
        if graphics.len() != 4 || guest.is_empty() { return Err("invalid installed renderer command".into()); }
        let graphics = general_supervisor::SurfaceGraphics {
            command: &graphics[1..3], output: Path::new(&graphics[3]), persistent,
        };
        return general_supervisor::run(java_args, guest, endpoints, Some(graphics), false, None, false, false);
    }
    if audio {
        let marker = right.iter().position(|arg| arg == "--installed-audio").ok_or("missing installed audio output")?;
        let (guest, output) = right.split_at(marker);
        if guest.is_empty() || output.len() != 2 { return Err("invalid installed audio output".into()); }
        return general_supervisor::run(java_args, guest, endpoints, None, false, Some(Path::new(&output[1])), false, false);
    }
    if native_assets { return general_supervisor::run(java_args, right, endpoints, None, true, None, false, false); }
    if threads { return general_supervisor::run(java_args, right, endpoints, None, false, None, true, false); }
    if callbacks { return general_supervisor::run(java_args, right, endpoints, None, false, None, false, true); }
    if general { return general_supervisor::run(java_args, right, endpoints, None, false, None, false, false); }
    if installed { return installed_native(java_args, right, endpoints); }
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
    let mask = register_native(&mut jr, &mut jw, &mut gr, &mut gw, with_assets, false)?;
    scalar_before_event(&mut jr, &mut jw, &mut gr, &mut gw, mask, 17)?;
    gw.write_all(b"17\n")?;
    native_callbacks(&mut jr, &mut jw, &mut gr, &mut gw, 17)?;
    let graphics_frame = if let Some((command, path, bad_draw)) = graphics_args {
        let mut host = spawn(command, None)?;
        let mut render_in = host.0.stdin.take().ok_or("graphics host input")?;
        let mut render_out = BufReader::new(host.0.stdout.take().ok_or("graphics host output")?);
        let mut frame = [0u8; 32 * 24 * 4];
        for expected in [1u32,2,3,4,5,6,10,11] {
            let mut graphics = [0u8; 24];
            gr.read_exact(&mut graphics)?;
            let graphics = graphics_transport::next_egl(
                graphics, expected, &mut gr, &mut gw, &mut render_in, &mut render_out, bad_draw,
            )?;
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
