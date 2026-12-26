//! Direct multi-class native session. The app controls its call order; no
//! fixture class names, ticket sequence or fixed expected scalar result.
use super::{asset_pipes::Endpoints, read, spawn, installed_graphics::render_surface};
use ddb_fixture_jni::general::{self as g, Plan, MAX_CALLS};
use std::{ffi::OsString, fs, io::{self, BufRead, BufReader, Read, Write}, path::Path};

fn line_into(reader: &mut impl BufRead, buf: &mut [u8]) -> Option<usize> {
    let mut bytes = Vec::new();
    (&mut *reader).take(buf.len() as u64).read_until(b'\n', &mut bytes).ok()?;
    if bytes.pop()? != b'\n' || bytes.len() >= buf.len() { return None; }
    buf[..bytes.len()].copy_from_slice(&bytes);
    Some(bytes.len())
}

fn send_plan(plan: &Plan, writer: &mut impl Write, surface_mode: bool, asset_mode: bool, audio_mode: bool) -> io::Result<()> {
    writeln!(writer, "{}\n{} {}", if audio_mode { 7 } else if asset_mode { 6 } else if surface_mode { 5 } else { 4 }, plan.class_count, plan.method_count)?;
    for class in &plan.classes[..plan.class_count] {
        writer.write_all(class.bytes())?;
        writer.write_all(b"\n")?;
    }
    for method in &plan.methods[..plan.method_count] {
        write!(writer, "{} {} ", method.owner, if method.is_static { "S" } else { "I" })?;
        writer.write_all(method.bytes())?;
        writer.write_all(b" ")?;
        let signature = g::SIGNATURES[method.signature];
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

pub(super) struct SurfaceGraphics<'a> {
    pub command: &'a [OsString],
    pub output: &'a Path,
}

pub(super) fn run(
    java_args: &[OsString], guest_args: &[OsString], endpoints: (Option<Endpoints>, Option<Endpoints>),
    graphics: Option<SurfaceGraphics<'_>>, native_asset_mode: bool, audio_output: Option<&Path>,
) -> Result<(), Box<dyn std::error::Error>> {
    let (jvm_assets, native_assets) = endpoints;
    if jvm_assets.is_none() { return Err("multi-class installed launch requires admitted Java asset service".into()); }
    let mut jvm = spawn(java_args, jvm_assets)?;
    let mut jr = BufReader::new(jvm.0.stdout.take().ok_or("JVM output")?);
    let mut jw = jvm.0.stdin.take().ok_or("JVM input")?;
    read(&mut jr, "JVM_GENERAL\n")?;
    let plan = Plan::read(|buf| line_into(&mut jr, buf)).ok_or("invalid general JNI declaration plan")?;
    if plan.methods[..plan.method_count].iter().any(|method| method.signature == 22) != graphics.is_some() {
        return Err("managed Surface declaration requires explicit installed graphics mode".into());
    }
    if plan.methods[..plan.method_count].iter().any(|method| method.signature == 29) != native_asset_mode
        || (native_asset_mode && graphics.is_some()) {
        return Err("AssetManager declaration requires explicit installed native asset mode".into());
    }
    if let Some(config) = graphics.as_ref() {
        if config.output.exists() || config.output.is_symlink() { return Err("installed graphics output already exists".into()); }
    }
    // Only the explicit native asset profile can inherit the authenticated
    // native peer, after validating the actual reflected declaration plan.
    // No native endpoints are inherited in scalar/graphics profiles.
    if audio_output.is_some_and(|path| path.exists() || path.is_symlink()) {
        return Err("installed audio output already exists".into());
    }
    let mut audio_worker = None;
    let guest_assets = if native_asset_mode {
        Some(native_assets.ok_or("missing admitted native asset peer")?)
    } else {
        drop(native_assets);
        if audio_output.is_some() {
            let (peer, request, reply) = super::asset_pipes::create_service()?;
            audio_worker = Some(std::thread::Builder::new().name("installed-audio".into()).spawn(
                move || super::audio_transport::capture_installed(request, reply)
            )?);
            Some(peer)
        } else { None }
    };
    let mut guest = spawn(guest_args, guest_assets)?;
    let mut gr = BufReader::new(guest.0.stdout.take().ok_or("guest output")?);
    let mut gw = guest.0.stdin.take().ok_or("guest input")?;
    send_plan(&plan, &mut gw, graphics.is_some(), native_asset_mode, audio_output.is_some())?;
    read(&mut gr, "GENERAL_READY\n").map_err(|_| io::Error::new(
        io::ErrorKind::InvalidData, "multi-class guest JNI_OnLoad registration not accepted",
    ))?;
    jw.write_all(b"REGISTER_GENERAL\n")?;
    read(&mut jr, "GENERAL_BOUND\n")?;
    gw.write_all(b"START\n")?;
    jw.write_all(b"GENERAL_ACK\n")?;
    eprintln!("DDB installed native declaration set: {} classes / {} methods", plan.class_count, plan.method_count);
    let mut presented: Option<([u32; 3], Vec<u8>)> = None;
    let mut native_asset_calls = 0;
    for count in 0..=MAX_CALLS {
        let mut buf = [0u8; 160];
        let length = line_into(&mut jr, &mut buf).ok_or("invalid general JNI call line")?;
        let line = &buf[..length];
        if line == b"JVM_DONE" {
            if count == 0 { return Err("no multi-class native call executed".into()); }
            if graphics.is_some() && presented.is_none() { return Err("no native Surface frame completed".into()); }
            if native_asset_mode && native_asset_calls == 0 { return Err("no admitted native asset scope completed".into()); }
            gw.write_all(b"END\n")?;
            if native_asset_mode {
                read(&mut gr, "ASSET_END_ACK\n")?;
                eprintln!("DDB installed native asset scopes: {native_asset_calls} calls, authenticated broker END acknowledged");
            }
            if audio_output.is_some() { read(&mut gr, "AUDIO_END_ACK\n")?; }
            read(&mut gr, "GENERAL_END\n")?;
            drop(gw);
            let mut extra = [0u8; 1];
            if gr.read(&mut extra)? != 0 || !guest.0.wait()?.success() {
                return Err("multi-class ARM64 process did not finish cleanly".into());
            }
            let captured_audio = match audio_worker.take() {
                Some(worker) => Some(worker.join().map_err(|_| "installed audio worker panicked")??),
                None => None,
            };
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
            if let (Some(config), Some(([generation, width, height], pixels))) = (graphics.as_ref(), presented.take()) {
                if pixels.len() != (width * height * 4) as usize {
                    return Err("installed Surface frame byte count".into());
                }
                fs::create_dir(config.output)?;
                let mut output = fs::OpenOptions::new().create_new(true).write(true).open(config.output.join("frame.rgba"))?;
                output.write_all(&pixels)?;
                let mut geometry = fs::OpenOptions::new().create_new(true).write(true).open(config.output.join("surface.txt"))?;
                writeln!(geometry, "{generation} {width} {height}")?;
                eprintln!("DDB actual installed native Surface frame retained after clean managed and ARM64 completion");
            }
            if let (Some(path), Some(audio)) = (audio_output, captured_audio) {
                let mut output = fs::OpenOptions::new().create_new(true).write(true).open(path)?;
                audio.write_wav(&mut output)?;
                eprintln!("DDB installed OpenSL audio: {} captured PCM frames, worker teardown and END acknowledged", audio.frames());
            }
            eprintln!("DDB installed multi-class native session: {count} completed ARM64 calls; managed Canvas output");
            io::stdout().write_all(&frame)?;
            return Ok(());
        }
        if count == MAX_CALLS { return Err("multi-class native call limit exceeded".into()); }
        let mut fields = line.split(|&b| b == b' ');
        if fields.next() != Some(b"JVM_GENERAL_CALL") { return Err("invalid general JNI call".into()); }
        let id = fields.next().and_then(g::index).filter(|&i| i < plan.method_count).ok_or("unadmitted JNI method ID")?;
        let packet = g::Call::parse(fields).ok_or("invalid JNI argument packet")?;
        let method = plan.methods[id];
        if !packet.valid(method.signature, plan.class_count)
            || (packet.alias && (method.is_static || packet.owner != method.owner)) {
            return Err("invalid JNI argument".into());
        }
        let [a,b,c] = packet.args;
        writeln!(gw, "C {id} {a} {b} {c} {} {} {} {} {}",
            packet.kind, packet.owner, u8::from(packet.alias), packet.utf16, packet.utf8)?;
        if packet.kind == g::REF_STRING {
            let mut hex = [0u8; g::MAX_HEX + 1];
            for expected in [packet.utf16 * 4, packet.utf8 * 2] {
                let len = line_into(&mut jr, &mut hex).ok_or("invalid bounded JNI String payload")?;
                if len != expected || hex[..len].iter().any(|&byte| g::hex_value(byte).is_none()) {
                    return Err("invalid bounded JNI String payload".into());
                }
                // Private same-session transport only; do not log contents.
                gw.write_all(&hex[..len])?;
                gw.write_all(b"\n")?;
                hex[..len].fill(0);
            }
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
            let config = graphics.as_ref().ok_or("Surface call outside installed graphics profile")?;
            if presented.is_some() { return Err("installed graphics profile admits one scoped native frame".into()); }
            let geometry = packet.args.map(|value| value as u32);
            let [generation, width, height] = geometry;
            let pixels = render_surface(&mut gr, &mut gw, config.command, generation, width, height)?;
            presented = Some((geometry, pixels));
        }
        let length = line_into(&mut gr, &mut buf).ok_or("invalid general JNI result line")?;
        let value = buf[..length].strip_prefix(b"GENERAL_RESULT ").and_then(g::integer)
            .filter(|&value| g::result_valid(method.signature, value)).ok_or("invalid general JNI result")?;
        if packet.kind == g::REF_ASSET {
            if !native_asset_mode { return Err("native AssetManager argument outside admitted asset profile".into()); }
            native_asset_calls += 1;
        }
        writeln!(jw, "GENERAL_RETURN {value}")?;
    }
    unreachable!()
}
