//! Direct multi-class native session. The app controls its call order; no
//! fixture class names, ticket sequence or fixed expected scalar result.
use super::{asset_pipes::Endpoints, command, read, Peer};
use ddb_fixture_jni::general::{self as g, Plan, MAX_CALLS};
use std::{ffi::OsString, fs, io::{self, BufRead, BufReader, Read, Write}, path::Path};

fn line_into(reader: &mut impl BufRead, buf: &mut [u8]) -> Option<usize> {
    let mut bytes = Vec::new();
    (&mut *reader).take(buf.len() as u64).read_until(b'\n', &mut bytes).ok()?;
    if bytes.pop()? != b'\n' || bytes.len() >= buf.len() { return None; }
    buf[..bytes.len()].copy_from_slice(&bytes);
    Some(bytes.len())
}

fn send_plan(plan: &Plan, writer: &mut impl Write) -> io::Result<()> {
    writeln!(writer, "{} {}", plan.class_count, plan.method_count)?;
    for class in &plan.classes[..plan.class_count] {
        writer.write_all(class.bytes())?;
        writer.write_all(b"\n")?;
    }
    for method in &plan.methods[..plan.method_count] {
        write!(writer, "{} {} ", method.owner, if method.is_static { "S" } else { "I" })?;
        writer.write_all(method.bytes())?;
        writer.write_all(b" ")?;
        let mut descriptor = [0; g::MAX_DESCRIPTOR];
        let signature = method.descriptor(plan, &mut descriptor)
            .ok_or_else(|| io::Error::other("invalid validated JNI descriptor"))?;
        writer.write_all(&signature[..signature.len()-1])?;
        writer.write_all(b"\n")?;
    }
    writer.flush()
}

fn array_payload(reader: &mut impl BufRead, writer: &mut impl Write, kind: usize, length: usize) -> io::Result<()> {
    let expected = g::array_hex_len(kind, length).ok_or_else(|| io::Error::other("bounded JNI array length"))?;
    let mut hex = [0u8; g::MAX_ARRAY_HEX + 1];
    let len = line_into(reader, &mut hex).ok_or_else(|| io::Error::other("invalid JNI array payload"))?;
    if len != expected || hex[..len].iter().any(|&b| g::hex_value(b).is_none()) {
        return Err(io::Error::other("invalid JNI array payload"));
    }
    writer.write_all(&hex[..len])?;
    writer.write_all(b"\n")?;
    hex[..len].fill(0);
    Ok(())
}

fn string_payload(reader: &mut impl BufRead, writer: &mut impl Write, utf16: usize, utf8: usize) -> Result<(), Box<dyn std::error::Error>> {
    let mut hex = [0u8; g::MAX_HEX + 1];
    for expected in [utf16 * 4, utf8 * 2] {
        let len = line_into(reader, &mut hex).ok_or("invalid bounded JNI String payload")?;
        if len != expected || hex[..len].iter().any(|&byte| g::hex_value(byte).is_none()) {
            return Err("invalid bounded JNI String payload".into());
        }
        // Private same-session transport only; do not log contents.
        writer.write_all(&hex[..len])?;
        writer.write_all(b"\n")?;
        hex[..len].fill(0);
    }
    Ok(())
}

fn reflection_result(
    gr: &mut impl BufRead, gw: &mut impl Write, jr: &mut impl BufRead, jw: &mut impl Write,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut buf = [0u8; 8];
    for _ in 0..g::REFLECTION_STEPS {
        let n = line_into(gr, &mut buf).ok_or("invalid reflection command")?;
        let (op, _, _) = g::reflection_command(&buf[..n]).ok_or("unsupported reflection command")?;
        jw.write_all(&buf[..n])?;
        jw.write_all(b"\n")?;
        jw.flush()?;
        if op == b'Z' { return Ok(()); }
        let n = line_into(jr, &mut buf).ok_or("missing reflection reply")?;
        if n != 2 || buf[0] != b'V' || g::hex_value(buf[1]).is_none() {
            return Err("invalid reflection reply".into());
        }
        gw.write_all(&buf[..n])?;
        gw.write_all(b"\n")?;
        gw.flush()?;
    }
    Err("JNI reflection operation budget exceeded".into())
}

// Declared before guest Peer so failure drops/terminates guest first. The
// capture thread then observes its private pipe EOF and is reaped, never
// publishing a partial stream.
struct AudioWorker(Option<std::thread::JoinHandle<io::Result<super::audio_transport::AudioStream>>>);
impl Drop for AudioWorker {
    fn drop(&mut self) {
        if let Some(worker) = self.0.take() { let _ = worker.join(); }
    }
}

/// The rest of the app's life, until its window closes.
pub(super) fn run(
    java: &[OsString], guest: &[OsString], (jvm_assets, native_assets): (Endpoints, Endpoints),
    renderer: &[OsString; 2], frames: &Path, sound: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    if frames.try_exists()? || sound.try_exists()? { return Err("the output already exists".into()); }
    let mut java = command(java)?;
    jvm_assets.install(&mut java);
    let mut jvm = Peer::start(java)?;
    let mut jr = BufReader::new(jvm.0.stdout.take().ok_or("JVM output")?);
    let mut jw = jvm.0.stdin.take().ok_or("JVM input")?;
    read(&mut jr, "JVM_GENERAL\n")?;
    let plan = Plan::read(|buf| line_into(&mut jr, buf)).ok_or("invalid general JNI declaration plan")?;
    let (audio, request, reply) = super::asset_pipes::create_service()?;
    let mut audio_worker = AudioWorker(Some(std::thread::Builder::new().name("installed-audio".into()).spawn(
        move || super::audio_transport::capture_installed(request, reply)
    )?));
    let (graphics, request, mut graphics_out) = super::asset_pipes::create_service()?;
    let mut graphics_in = BufReader::new(request);
    let mut guest = command(guest)?;
    native_assets.install(&mut guest);
    audio.install_at(&mut guest, 5, 6);
    graphics.install_at(&mut guest, 7, 8);
    let mut guest = Peer::start(guest)?;
    let mut gr = BufReader::new(guest.0.stdout.take().ok_or("guest output")?);
    let mut gw = guest.0.stdin.take().ok_or("guest input")?;
    send_plan(&plan, &mut gw)?;
    read(&mut gr, "GENERAL_READY\n").map_err(|_| io::Error::new(
        io::ErrorKind::InvalidData, "multi-class guest JNI_OnLoad registration not accepted",
    ))?;
    jw.write_all(b"REGISTER_GENERAL\n")?;
    read(&mut jr, "GENERAL_BOUND\n")?;
    gw.write_all(b"START\n")?;
    jw.write_all(b"GENERAL_ACK\n")?;
    eprintln!("DDB installed native declaration set: {} classes / {} methods", plan.class_count, plan.method_count);
    let mut persistent_graphics = super::persistent_graphics::PersistentGraphics::new();
    const MAX_PRESENTS: usize = 8;
    let mut presented: Vec<([u32; 3], Vec<u8>)> = Vec::new();
    let mut native_asset_calls = 0;
    // A live session lasts until its viewer window closes.
    let max_calls = if std::env::var_os("DDB_LIVE").is_some() { usize::MAX } else { MAX_CALLS };
    for count in 0..=max_calls {
        let mut buf = [0u8; 160];
        let length = line_into(&mut jr, &mut buf).ok_or("invalid general JNI call line")?;
        let line = &buf[..length];
        if line == b"JVM_DONE" {
            if count == 0 { return Err("no multi-class native call executed".into()); }
            if !persistent_graphics.is_retired() { return Err("persistent Surface retained at session termination".into()); }
            if presented.is_empty() { return Err("no native Surface frame completed".into()); }
            if native_asset_calls == 0 { return Err("no admitted native asset scope completed".into()); }
            gw.write_all(b"END\n")?;
            read(&mut gr, "ASSET_END_ACK\n")?;
            eprintln!("DDB installed native asset scopes: {native_asset_calls} calls, authenticated broker END acknowledged");
            read(&mut gr, "AUDIO_END_ACK\n")?;
            read(&mut gr, "GENERAL_END\n")?;
            drop(gw);
            let mut extra = [0u8; 1];
            if gr.read(&mut extra)? != 0 || !guest.0.wait()?.success() {
                return Err("multi-class ARM64 process did not finish cleanly".into());
            }
            if graphics_in.read(&mut extra)? != 0 { return Err("unexpected graphics bytes outside authorized scope".into()); }
            let audio = audio_worker.0.take().ok_or("installed audio worker missing")?.join().map_err(|_| "installed audio worker panicked")??;
            jw.write_all(b"INSTALLED_ACK\n")?;
            drop(jw);
            let mut frame = Vec::new();
            jr.take(4097).read_to_end(&mut frame)?;
            if frame.is_empty() || frame.len() > 4096 || !jvm.0.wait()?.success() {
                return Err("multi-class JVM did not complete bounded managed frame".into());
            }
            // A successful renderer/post receipt alone is insufficient:
            // the guest scope must end, host rechecks Surface validity,
            // JNI result returns to app, and managed lifecycle ends cleanly.
            fs::create_dir(frames)?;
            let open = |name: &str| fs::File::create_new(frames.join(name));
            let mut manifest = open("frames.txt")?;
            for (i, ([generation, width, height], pixels)) in presented.iter().enumerate() {
                if pixels.len() != (*width * *height * 4) as usize {
                    return Err("installed Surface frame byte count".into());
                }
                let index = i + 1;
                open(&format!("frame-{index}.rgba"))?.write_all(pixels)?;
                writeln!(manifest, "{index} {generation} {width} {height}")?;
            }
            let ([generation, width, height], pixels) = presented.last().ok_or("no native frame completed")?;
            open("frame.rgba")?.write_all(pixels)?;
            writeln!(open("surface.txt")?, "{generation} {width} {height}")?;
            eprintln!("DDB {} actual installed native Surface frames retained after clean managed and ARM64 completion", presented.len());
            audio.write_wav(&mut fs::File::create_new(sound)?)?;
            eprintln!("DDB installed OpenSL audio: {} captured PCM frames, worker teardown and END acknowledged", audio.frames());
            eprintln!("DDB installed multi-class native session: {count} completed ARM64 calls; managed Canvas output");
            io::stdout().write_all(&frame)?;
            return Ok(());
        }
        if count == max_calls { return Err("multi-class native call limit exceeded".into()); }
        let mut fields = line.split(|&b| b == b' ');
        if fields.next() != Some(b"JVM_GENERAL_CALL") { return Err("invalid general JNI call".into()); }
        let id = fields.next().and_then(g::index).filter(|&i| i < plan.method_count).ok_or("unadmitted JNI method ID")?;
        let packet = g::Call::parse(fields).ok_or("invalid JNI argument packet")?;
        let method = plan.methods[id];
        if !method.valid_packet(packet, plan.class_count) {
            return Err("invalid JNI argument".into());
        }
        let [a,b,c] = packet.args;
        write!(gw, "C {id} {a} {b} {c} {} {} {} {} {}",
            packet.kind, packet.owner, u8::from(packet.alias), packet.utf16, packet.utf8)?;
        if let Some(value) = packet.trailing_scalar() { write!(gw, " {value}")?; }
        gw.write_all(b"\n")?;
        if method.signature == g::REFLECTION {
            gw.flush()?;
            reflection_result(&mut gr, &mut gw, &mut jr, &mut jw)?;
            continue;
        }
        if packet.kind == g::REF_STRING { string_payload(&mut jr, &mut gw, packet.utf16, packet.utf8)?; }
        if method.signature == 34 {
            let len = line_into(&mut jr, &mut buf).ok_or("invalid second JNI String header")?;
            let header = buf[..len].strip_prefix(b"SECOND_STRING ")
                .and_then(|fields| g::SecondString::parse(fields.split(|&b| b == b' ')))
                .filter(|&header| header.valid(packet)).ok_or("invalid second JNI String header")?;
            writeln!(gw, "SECOND_STRING {} {} {} {}", header.kind, u8::from(header.alias), header.utf16, header.utf8)?;
            if header.kind == g::REF_STRING { string_payload(&mut jr, &mut gw, header.utf16, header.utf8)?; }
        }
        if matches!(method.signature, 30 | 31) {
            let length = line_into(&mut gr, &mut buf).ok_or("JNI String call failed before a valid return receipt")?;
            let receipt = buf[..length].strip_prefix(b"GENERAL_STRING_RESULT ")
                .and_then(|fields| g::StringReceipt::parse(fields.split(|&b| b == b' ')))
                .filter(|&r| r.valid(method.signature, packet)).ok_or("invalid JNI String return receipt")?;
            writeln!(jw, "GENERAL_STRING_RETURN {} {} {}", receipt.kind, receipt.utf16, receipt.utf8)?;
            if matches!(receipt.kind, g::STRING_NEW_UTF16 | g::STRING_NEW_UTF8) {
                let mut hex = [0u8; g::MAX_HEX + 1];
                for expected in [receipt.utf16 * 4, receipt.utf8 * 2] {
                    let len = line_into(&mut gr, &mut hex).ok_or("invalid JNI String return payload")?;
                    if len != expected || hex[..len].iter().any(|&b| g::hex_value(b).is_none()) {
                        return Err("invalid JNI String return payload".into());
                    }
                    jw.write_all(&hex[..len])?;
                    jw.write_all(b"\n")?;
                    hex[..len].fill(0);
                }
            }
            continue;
        }
        if let Some((input, output)) = g::array_signature(method.signature) {
            if input != 0 && packet.kind == input {
                array_payload(&mut jr, &mut gw, input, packet.args[0] as usize)?;
            }
            let length = line_into(&mut gr, &mut buf).ok_or("JNI array call failed before a valid return receipt")?;
            let receipt = buf[..length].strip_prefix(b"GENERAL_ARRAY_RESULT ")
                .and_then(|fields| g::ArrayReceipt::parse(fields.split(|&b| b == b' ')))
                .filter(|&receipt| receipt.valid(method.signature, packet)).ok_or("invalid JNI array return receipt")?;
            writeln!(jw, "GENERAL_ARRAY_RETURN {} {} {}", receipt.kind, receipt.result_len, receipt.input_len)?;
            if input != 0 && packet.kind == input {
                array_payload(&mut gr, &mut jw, input, receipt.input_len)?;
            }
            if matches!(receipt.kind, g::ARRAY_NEW_BYTE | g::ARRAY_NEW_INT) {
                array_payload(&mut gr, &mut jw, output, receipt.result_len)?;
            }
            continue;
        }
        if packet.kind == g::REF_SURFACE {
            let geometry = packet.args.map(|value| value as u32);
            let frames = persistent_graphics.call(&mut graphics_in, &mut graphics_out, renderer, geometry, MAX_PRESENTS - presented.len())?;
            presented.extend(frames.into_iter().map(|pixels| (geometry, pixels)));
        }
        let length = line_into(&mut gr, &mut buf).ok_or("invalid general JNI result line")?;
        let value = buf[..length].strip_prefix(b"GENERAL_RESULT ").and_then(g::integer)
            .filter(|&value| g::result_valid(method.signature, value)).ok_or("invalid general JNI result")?;
        if packet.kind == g::REF_ASSET { native_asset_calls += 1; }
        writeln!(jw, "GENERAL_RETURN {value}")?;
    }
    unreachable!()
}
