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

fn send_plan(plan: &Plan, writer: &mut impl Write, surface_mode: bool, asset_mode: bool, audio_mode: bool, thread_mode: bool, persistent: bool, callback_mode: bool) -> io::Result<()> {
    writeln!(writer, "{}\n{} {}", if callback_mode && persistent && audio_mode && asset_mode && surface_mode { 13 } else if callback_mode { 12 } else if persistent && audio_mode && asset_mode && surface_mode { 11 } else if persistent { 10 } else if thread_mode { 8 } else if audio_mode && asset_mode && surface_mode { 9 } else if audio_mode { 7 } else if asset_mode { 6 } else if surface_mode { 5 } else { 4 }, plan.class_count, plan.method_count)?;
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

struct WorkerProgress {
    last: u32,
    completed: u32,
}

/// Only explicit primitive thread mode may interleave these bounded
/// guest worker controls; all actual JVM attach/detach acknowledgements
/// originate from the owner native frame's real HotSpot thread lease.
fn scalar_result(
    gr: &mut impl BufRead, gw: &mut impl Write, jr: &mut impl BufRead, jw: &mut impl Write,
    mode: bool, callback_mode: bool, is_static: bool, signature: usize, progress: &mut WorkerProgress,
) -> Result<i64, Box<dyn std::error::Error>> {
    let mut worker = None;
    let mut callbacks = [None; g::MAX_CALLBACK_METHODS];
    let mut methods = 0;
    let mut controls = 0;
    let mut context_step = 0;
    for _ in 0..=128 {
        let mut buf = [0u8; 160];
        let len = line_into(gr, &mut buf).ok_or("invalid general JNI result line")?;
        let line = &buf[..len];
        if let Some(result) = line.strip_prefix(b"GENERAL_RESULT ") {
            if worker.is_some() { return Err("JNI worker still attached before native result".into()); }
            if signature==g::CONTEXT_ASSETS && context_step!=2 {return Err("missing actual Context.getAssets receipt".into());}
            return g::integer(result).filter(|&v| g::result_valid(signature, v)).ok_or_else(|| "invalid general JNI result".into());
        }
        if signature==g::CONTEXT_ASSETS {
            let (expected,reply) = match context_step {
                0 => (b"CONTEXT_LOOKUP".as_slice(),"CONTEXT_METHOD\n"),
                1 => (b"CONTEXT_GET_ASSETS".as_slice(),"CONTEXT_ASSETS_READY\n"),
                _ => return Err("repeated Context asset invocation".into()),
            };
            if line!=expected {return Err("invalid Context asset invocation".into());}
            jw.write_all(line)?;jw.write_all(b"\n")?;jw.flush()?;
            read(jr,reply)?;
            gw.write_all(reply.as_bytes())?;gw.flush()?;
            context_step+=1;
            continue;
        }
        if line.starts_with(b"CALLBACK_") {
            if !callback_mode || is_static || !g::primitive_signature(signature) || controls == g::MAX_CALLBACK_CONTROLS {
                return Err("unexpected control outside admitted app JNI callback scope".into());
            }
            controls += 1;
            let request = g::CallbackRequest::parse(line).ok_or("invalid app JNI callback request")?;
            let (slot, kind, lookup) = match request {
                g::CallbackRequest::Lookup { slot, kind, .. } if slot == methods => (slot, kind, true),
                g::CallbackRequest::Invoke { slot, kind, .. } if callbacks[slot] == Some(kind) => (slot, kind, false),
                _ => return Err("invalid app JNI callback method token".into()),
            };
            jw.write_all(line)?;
            jw.write_all(b"\n")?;
            jw.flush()?;
            let len = line_into(jr, &mut buf).ok_or("missing actual JVM callback reply")?;
            let mut fields = buf[..len].split(|&b| b == b' ');
            let command = fields.next();
            if fields.next().and_then(g::index) != Some(slot) { return Err("invalid actual JVM callback token".into()); }
            if lookup {
                if command != Some(b"CALLBACK_METHOD") || fields.next().is_some() {
                    return Err("invalid actual JVM callback method acknowledgement".into());
                }
                callbacks[slot] = Some(kind);
                methods += 1;
            } else if command != Some(b"CALLBACK_VALUE") || !fields.next().and_then(g::integer)
                .is_some_and(|value| g::callback_value_valid(kind, value, true)) || fields.next().is_some() {
                return Err("invalid actual JVM callback result".into());
            }
            gw.write_all(&buf[..len])?;
            gw.write_all(b"\n")?;
            gw.flush()?;
            continue;
        }
        if !mode || !(signature < 16 || matches!(signature, 18..=20)) {
            return Err("unexpected worker control outside admitted JNI thread profile".into());
        }
        let mut parts = line.split(|&b| b == b' ');
        let kind = parts.next().ok_or("invalid worker message")?;
        let ticket = parts.next().and_then(g::index).and_then(|n| u32::try_from(n).ok())
            .filter(|n| (1..=64).contains(n)).ok_or("invalid worker ticket")?;
        if parts.next().is_some() { return Err("invalid worker control".into()); }
        match kind {
            b"THREAD_ATTACH" if worker.is_none() && ticket > progress.last => {
                writeln!(jw, "JVM_THREAD_ATTACH {ticket}")?;
                let len = line_into(jr, &mut buf).ok_or("missing actual HotSpot worker attachment")?;
                let mut parts = buf[..len].split(|&b| b == b' ');
                if parts.next() != Some(b"JVM_THREAD_ATTACHED") || parts.next().and_then(g::index) != Some(ticket as usize) {
                    return Err("invalid HotSpot attachment reply".into());
                }
                let version = parts.next().and_then(g::integer).and_then(|v| i32::try_from(v).ok())
                    .filter(|&v| v >= ddb_fixture_jni::VERSION).ok_or("invalid actual HotSpot worker JNI version")?;
                if parts.next().is_some() { return Err("invalid HotSpot attachment reply".into()); }
                worker = Some(ticket);
                progress.last = ticket;
                writeln!(gw, "THREAD_ATTACHED {ticket} {version}")?;
            },
            b"THREAD_DETACH" if worker == Some(ticket) => {
                writeln!(jw, "JVM_THREAD_DETACH {ticket}")?;
                read(jr, &format!("JVM_THREAD_DETACHED {ticket}\n"))?;
                worker = None;
                progress.completed += 1;
                writeln!(gw, "THREAD_DETACHED {ticket}")?;
            },
            _ => return Err("unmatched JNI worker attachment/detachment".into()),
        }
    }
    Err("JNI worker control budget exceeded".into())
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

pub(super) struct SurfaceGraphics<'a> {
    pub command: &'a [OsString],
    pub output: &'a Path,
    pub persistent: bool,
}

pub(super) fn run(
    java_args: &[OsString], guest_args: &[OsString], endpoints: (Option<Endpoints>, Option<Endpoints>),
    graphics: Option<SurfaceGraphics<'_>>, native_asset_mode: bool, audio_output: Option<&Path>, thread_mode: bool, callback_mode: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let (jvm_assets, native_assets) = endpoints;
    if jvm_assets.is_none() { return Err("multi-class installed launch requires admitted Java asset service".into()); }
    let mut jvm = spawn(java_args, jvm_assets)?;
    let mut jr = BufReader::new(jvm.0.stdout.take().ok_or("JVM output")?);
    let mut jw = jvm.0.stdin.take().ok_or("JVM input")?;
    read(&mut jr, "JVM_GENERAL\n")?;
    let plan = Plan::read(|buf| line_into(&mut jr, buf)).ok_or("invalid general JNI declaration plan")?;
    if plan.methods[..plan.method_count].iter().any(|method| g::surface_signature(method.signature)) != graphics.is_some() {
        return Err("managed Surface declaration requires explicit installed graphics mode".into());
    }
    if plan.methods[..plan.method_count].iter().any(|method| g::asset_signature(method.signature)) != native_asset_mode {
        return Err("AssetManager declaration requires explicit installed native asset mode".into());
    }
    if thread_mode && (graphics.is_some() || native_asset_mode || audio_output.is_some()
        || plan.methods[..plan.method_count].iter().any(|method| !(method.signature < 16 || matches!(method.signature, 18..=20)))) {
        return Err("JNI thread profile admits only bounded primitive callbacks".into());
    }
    if callback_mode && (thread_mode || (!(native_asset_mode && audio_output.is_some() && graphics.as_ref().is_some_and(|config| config.persistent))
        && (graphics.is_some() || native_asset_mode || audio_output.is_some() || plan.methods[..plan.method_count].iter().any(|method| !g::primitive_signature(method.signature))))) {
        return Err("JNI callback profile admits only bounded primitive app callbacks".into());
    }
    if let Some(config) = graphics.as_ref() {
        if config.output.exists() || config.output.is_symlink() { return Err("installed graphics output already exists".into()); }
    }
    // Only the explicit native asset profile can inherit the authenticated
    // native peer, after validating the actual reflected declaration plan.
    // Combined mode assigns a separate pair to every service; JNI retains stdio.
    if audio_output.is_some_and(|path| path.exists() || path.is_symlink()) {
        return Err("installed audio output already exists".into());
    }
    let persistent = graphics.as_ref().is_some_and(|config| config.persistent);
    let combined = native_asset_mode && graphics.is_some() && audio_output.is_some();
    if persistent && (thread_mode || (!combined && (native_asset_mode || audio_output.is_some()))) {
        return Err("persistent Surface requires standalone or complete combined graphics profile".into());
    }
    if native_asset_mode && (graphics.is_some() || audio_output.is_some()) && !combined { return Err("invalid partial combined profile".into()); }
    let mut audio_worker = AudioWorker(None);
    let mut audio_peer = None;
    let mut graphics_peer = None;
    let mut graphics_io = None;
    if combined {
        let (peer, request, reply) = super::asset_pipes::create_service()?;
        audio_worker.0 = Some(std::thread::Builder::new().name("installed-audio".into()).spawn(
            move || super::audio_transport::capture_installed(request, reply)
        )?);
        audio_peer = Some(peer);
        let (peer, request, reply) = super::asset_pipes::create_service()?;
        graphics_peer = Some(peer);
        graphics_io = Some((BufReader::new(request), reply));
    }
    let guest_assets = if native_asset_mode {
        Some(native_assets.ok_or("missing admitted native asset peer")?)
    } else {
        drop(native_assets);
        if audio_output.is_some() {
            let (peer, request, reply) = super::asset_pipes::create_service()?;
            audio_worker.0 = Some(std::thread::Builder::new().name("installed-audio".into()).spawn(
                move || super::audio_transport::capture_installed(request, reply)
            )?);
            Some(peer)
        } else { None }
    };
    let mut guest = super::spawn_services(guest_args, guest_assets, audio_peer, graphics_peer)?;
    let mut gr = BufReader::new(guest.0.stdout.take().ok_or("guest output")?);
    let mut gw = guest.0.stdin.take().ok_or("guest input")?;
    send_plan(&plan, &mut gw, graphics.is_some(), native_asset_mode, audio_output.is_some(), thread_mode, persistent, callback_mode)?;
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
    let mut worker_progress = WorkerProgress { last: 0, completed: 0 };
    for count in 0..=MAX_CALLS {
        let mut buf = [0u8; 160];
        let length = line_into(&mut jr, &mut buf).ok_or("invalid general JNI call line")?;
        let line = &buf[..length];
        if line == b"JVM_DONE" {
            if count == 0 { return Err("no multi-class native call executed".into()); }
            if thread_mode && worker_progress.completed == 0 { return Err("no actual JNI worker attach/detach completed".into()); }
            if persistent && !persistent_graphics.is_retired() { return Err("persistent Surface retained at session termination".into()); }
            if graphics.is_some() && presented.is_empty() { return Err("no native Surface frame completed".into()); }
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
            if let Some((mut reader, _)) = graphics_io.take() {
                if reader.read(&mut extra)? != 0 { return Err("unexpected graphics bytes outside authorized scope".into()); }
            }
            let captured_audio = match audio_worker.0.take() {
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
            if let Some(config) = graphics.as_ref() {
                fs::create_dir(config.output)?;
                let open = |name: &str| fs::OpenOptions::new().create_new(true).write(true).open(config.output.join(name));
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
            }
            if let (Some(path), Some(audio)) = (audio_output, captured_audio) {
                let mut output = fs::OpenOptions::new().create_new(true).write(true).open(path)?;
                audio.write_wav(&mut output)?;
                eprintln!("DDB installed OpenSL audio: {} captured PCM frames, worker teardown and END acknowledged", audio.frames());
            }
            if thread_mode { eprintln!("DDB installed JNI worker leases: {} actual HotSpot attach/detach cycles", worker_progress.completed); }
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
        if !method.valid_packet(packet, plan.class_count) {
            return Err("invalid JNI argument".into());
        }
        let [a,b,c] = packet.args;
        write!(gw, "C {id} {a} {b} {c} {} {} {} {} {}",
            packet.kind, packet.owner, u8::from(packet.alias), packet.utf16, packet.utf8)?;
        if let Some(value) = packet.surface_int { write!(gw, " {value}")?; }
        gw.write_all(b"\n")?;
        if packet.kind == g::REF_STRING || method.string_payload(packet) { string_payload(&mut jr, &mut gw, packet.utf16, packet.utf8)?; }
        if packet.kind == g::REF_OBJECT_ARRAY {
            let mut hex = [0u8; g::MAX_OBJECT_ARRAY * 2 + 1];
            let len = line_into(&mut jr, &mut hex).ok_or("invalid object array payload")?;
            let mut ids = [0; g::MAX_OBJECT_ARRAY];
            g::object_array_ids(&method, packet, &hex[..len], &mut ids).ok_or("invalid object array identities")?;
            gw.write_all(&hex[..len])?;
            gw.write_all(b"\n")?;
        }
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
            let config = graphics.as_ref().ok_or("Surface call outside installed graphics profile")?;
            if !persistent && presented.len() == MAX_PRESENTS { return Err("installed graphics frame budget exceeded".into()); }
            let geometry = packet.args.map(|value| value as u32);
            let [generation, width, height] = geometry;
            let frames = if persistent {
                if let Some((reader, writer)) = graphics_io.as_mut() {
                    persistent_graphics.call(reader, writer, config.command, geometry, MAX_PRESENTS - presented.len())?
                } else {
                    persistent_graphics.call(&mut gr, &mut gw, config.command, geometry, MAX_PRESENTS - presented.len())?
                }
            } else if let Some((reader, writer)) = graphics_io.as_mut() {
                render_surface(reader, writer, config.command, generation, width, height, MAX_PRESENTS - presented.len())?
            } else { render_surface(&mut gr, &mut gw, config.command, generation, width, height, MAX_PRESENTS - presented.len())? };
            presented.extend(frames.into_iter().map(|pixels| (geometry, pixels)));
        }
        let value = scalar_result(&mut gr, &mut gw, &mut jr, &mut jw,
            thread_mode, callback_mode, method.is_static, method.signature, &mut worker_progress)?;
        if matches!(packet.kind, g::REF_ASSET | g::REF_CONTEXT) {
            if !native_asset_mode { return Err("native AssetManager argument outside admitted asset profile".into()); }
            native_asset_calls += 1;
        }
        writeln!(jw, "GENERAL_RETURN {value}")?;
    }
    unreachable!()
}
