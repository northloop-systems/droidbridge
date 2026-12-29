//! Carries each call of a native method from Java to the app's ARM64 side, and the
//! result back. Neither side is trusted to keep to the rules, so all is checked.
use super::{asset_pipes::{self, Endpoints}, audio_transport::{self, AudioStream}, side::Side, Result};
use ddb_fixture_jni::general::{self as g, Plan};
use std::{ffi::OsString, fs, io::{self, Write}, path::Path, thread::{self, JoinHandle}};

/// What follows a word in a line, if it is right.
fn after<'a, T>(line: &'a [u8], word: &[u8], parse: impl FnOnce(&mut dyn Iterator<Item = &'a [u8]>) -> Option<T>) -> Option<T> {
    let mut fields = line.split(|&b| b == b' ');
    (fields.next()? == word).then(|| parse(&mut fields)).flatten()
}

/// The contents of a text: its units, then its bytes.
fn text(from: &mut Side, to: &mut Side, utf16: usize, utf8: usize, problem: &'static str) -> Result<()> {
    from.pass(to, utf16 * 4, problem)?;
    from.pass(to, utf8 * 2, problem)
}
fn array(from: &mut Side, to: &mut Side, kind: usize, length: usize) -> Result<()> {
    from.pass(to, g::array_hex_len(kind, length).ok_or("bounded JNI array length")?, "invalid JNI array payload")
}

/// The app asks Java about the objects of a call, until it returns one of them.
fn reflection(java: &mut Side, app: &mut Side) -> Result<()> {
    for _ in 0..g::REFLECTION_STEPS {
        app.flush()?;
        let question = app.line("invalid reflection command")?;
        let (does, _, _) = g::reflection_command(&question).ok_or("unsupported reflection command")?;
        java.write(&question)?;
        if does == b'Z' { return Ok(()); }
        java.flush()?;
        let answer = java.line("missing reflection reply")?;
        if !matches!(answer[..], [b'V', place] if g::hex_value(place).is_some()) { return Err("invalid reflection reply".into()); }
        app.write(&answer)?;
    }
    Err("JNI reflection operation budget exceeded".into())
}

fn call(plan: &Plan, line: &[u8], java: &mut Side, app: &mut Side) -> Result<()> {
    let (id, packet) = after(line, b"JVM_GENERAL_CALL", |fields| Some((fields.next().and_then(g::index), g::Call::parse(fields)))).ok_or("invalid general JNI call")?;
    let id = id.filter(|&id| id < plan.method_count).ok_or("unadmitted JNI method ID")?;
    let packet = packet.ok_or("invalid JNI argument packet")?;
    let method = plan.methods[id];
    if !method.valid_packet(packet, plan.class_count) { return Err("invalid JNI argument".into()); }
    app.write(format!("C {id} {packet}").as_bytes())?;
    if method.signature == g::REFLECTION { return reflection(java, app); }

    const ARGUMENT: &str = "invalid bounded JNI String payload";
    if packet.kind == g::REF_STRING { text(java, app, packet.utf16, packet.utf8, ARGUMENT)?; }
    if method.signature == 34 {
        let line = java.line("invalid second JNI String header")?;
        let second = after(&line, b"SECOND_STRING", |fields| g::SecondString::parse(fields)).filter(|second| second.valid(packet)).ok_or("invalid second JNI String header")?;
        app.write(&line)?;
        if second.kind == g::REF_STRING { text(java, app, second.utf16, second.utf8, ARGUMENT)?; }
    }
    let arrays = g::array_signature(method.signature);
    let input = arrays.map(|(input, _)| input).filter(|&input| input != 0 && packet.kind == input);
    if let Some(input) = input { array(java, app, input, usize::try_from(packet.args[0])?)?; }
    app.flush()?;

    if matches!(method.signature, 30 | 31) {
        let line = app.line("JNI String call failed before a valid return receipt")?;
        let receipt = after(&line, b"GENERAL_STRING_RESULT", |fields| g::StringReceipt::parse(fields)).filter(|receipt| receipt.valid(method.signature, packet)).ok_or("invalid JNI String return receipt")?;
        java.write(format!("GENERAL_STRING_RETURN {} {} {}", receipt.kind, receipt.utf16, receipt.utf8).as_bytes())?;
        if matches!(receipt.kind, g::STRING_NEW_UTF16 | g::STRING_NEW_UTF8) { text(app, java, receipt.utf16, receipt.utf8, "invalid JNI String return payload")?; }
    } else if let Some((_, output)) = arrays {
        let line = app.line("JNI array call failed before a valid return receipt")?;
        let receipt = after(&line, b"GENERAL_ARRAY_RESULT", |fields| g::ArrayReceipt::parse(fields)).filter(|receipt| receipt.valid(method.signature, packet)).ok_or("invalid JNI array return receipt")?;
        java.write(format!("GENERAL_ARRAY_RETURN {} {} {}", receipt.kind, receipt.result_len, receipt.input_len).as_bytes())?;
        if let Some(input) = input { array(app, java, input, receipt.input_len)?; }
        if matches!(receipt.kind, g::ARRAY_NEW_BYTE | g::ARRAY_NEW_INT) { array(app, java, output, receipt.result_len)?; }
    } else {
        let line = app.line("invalid general JNI result line")?;
        let value = after(&line, b"GENERAL_RESULT", |fields| g::integer(fields.next()?)).filter(|&value| g::result_valid(method.signature, value)).ok_or("invalid general JNI result")?;
        java.write(format!("GENERAL_RETURN {value}").as_bytes())?;
    }
    Ok(())
}

/// Receives sound for as long as the app holds its end of the pipe.
struct Listener(Option<JoinHandle<io::Result<AudioStream>>>);
impl Listener {
    fn finish(mut self) -> Result<AudioStream> {
        let thread = self.0.take().ok_or("installed audio worker missing")?;
        Ok(thread.join().map_err(|_| "installed audio worker panicked")??)
    }
}
impl Drop for Listener { fn drop(&mut self) { if let Some(thread) = self.0.take() { let _ = thread.join(); } } }

/// The rest of the app's life.
pub fn run(java: &[OsString], app: &[OsString], (java_assets, app_assets): (Endpoints, Endpoints), sound: &Path) -> Result<()> {
    if sound.try_exists()? { return Err("the output already exists".into()); }
    let mut java = Side::start(java, |command| java_assets.install(command, 3, 4))?;
    java.hear("JVM_GENERAL")?;
    let mut lines = Vec::new();
    let plan = Plan::read(|buffer| {
        let line = java.line("").ok()?;
        buffer.get_mut(..line.len())?.copy_from_slice(&line);
        lines.push(line);
        lines.last().map(Vec::len)
    }).ok_or("invalid general JNI declaration plan")?;

    let (audio, request, reply) = asset_pipes::create_service()?;
    // Before the app, so that on a failure the app ends first, and then this.
    let listener = Listener(Some(thread::Builder::new().name("installed-audio".into()).spawn(move || audio_transport::capture_installed(request, reply))?));
    let mut app = Side::start(app, |command| { app_assets.install(command, 3, 4); audio.install(command, 5, 6); })?;
    for line in &lines { app.write(line)?; }
    app.flush()?;
    app.hear("GENERAL_READY").map_err(|error| format!("multi-class guest JNI_OnLoad registration not accepted: {error}"))?;
    java.say("REGISTER_GENERAL")?;
    java.hear("GENERAL_BOUND")?;
    app.say("START")?;
    java.say("GENERAL_ACK")?;
    eprintln!("DDB installed native declaration set: {} classes / {} methods", plan.class_count, plan.method_count);

    let mut calls = 0u64;
    loop {
        let line = java.line("invalid general JNI call line")?;
        if line == b"JVM_DONE" { break; }
        call(&plan, &line, &mut java, &mut app)?;
        java.flush()?;
        calls += 1;
    }
    if calls == 0 { return Err("no multi-class native call executed".into()); }
    app.say("END")?;
    for word in ["ASSET_END_ACK", "AUDIO_END_ACK", "GENERAL_END"] { app.hear(word)?; }
    if app.finish(0)?.is_none() { return Err("multi-class ARM64 process did not finish cleanly".into()); }
    let audio = listener.finish()?;
    java.say("INSTALLED_ACK")?;
    let result = java.finish(4096)?.filter(|result| !result.is_empty()).ok_or("multi-class JVM did not complete bounded managed frame")?;
    audio.write_wav(&mut fs::File::create_new(sound)?)?;
    eprintln!("DDB installed multi-class native session: {calls} completed ARM64 calls, {} captured PCM frames", audio.frames());
    io::stdout().write_all(&result)?;
    Ok(())
}
