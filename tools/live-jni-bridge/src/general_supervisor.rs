//! Direct multi-class native session. The app controls its call order; no
//! fixture class names, ticket sequence or fixed expected scalar result.
use super::{asset_pipes::Endpoints, read, spawn};
use ddb_fixture_jni::general::{self as g, Plan, MAX_CALLS};
use std::{ffi::OsString, io::{self, BufRead, BufReader, Read, Write}};

fn line_into(reader: &mut impl BufRead, buf: &mut [u8]) -> Option<usize> {
    let mut bytes = Vec::new();
    (&mut *reader).take(buf.len() as u64).read_until(b'\n', &mut bytes).ok()?;
    if bytes.pop()? != b'\n' || bytes.len() >= buf.len() { return None; }
    buf[..bytes.len()].copy_from_slice(&bytes);
    Some(bytes.len())
}

fn send_plan(plan: &Plan, writer: &mut impl Write) -> io::Result<()> {
    writeln!(writer, "4\n{} {}", plan.class_count, plan.method_count)?;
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

pub(super) fn run(
    java_args: &[OsString], guest_args: &[OsString], endpoints: (Option<Endpoints>, Option<Endpoints>),
) -> Result<(), Box<dyn std::error::Error>> {
    let (jvm_assets, unused_native_assets) = endpoints;
    if jvm_assets.is_none() { return Err("multi-class installed launch requires admitted Java asset service".into()); }
    // This ABI provides no native asset service.
    drop(unused_native_assets);
    let mut jvm = spawn(java_args, jvm_assets)?;
    let mut guest = spawn(guest_args, None)?;
    let mut jr = BufReader::new(jvm.0.stdout.take().ok_or("JVM output")?);
    let mut gr = BufReader::new(guest.0.stdout.take().ok_or("guest output")?);
    let mut jw = jvm.0.stdin.take().ok_or("JVM input")?;
    let mut gw = guest.0.stdin.take().ok_or("guest input")?;
    read(&mut jr, "JVM_GENERAL\n")?;
    let plan = Plan::read(|buf| line_into(&mut jr, buf)).ok_or("invalid general JNI declaration plan")?;
    send_plan(&plan, &mut gw)?;
    read(&mut gr, "GENERAL_READY\n").map_err(|_| io::Error::new(
        io::ErrorKind::InvalidData, "multi-class guest JNI_OnLoad registration not accepted",
    ))?;
    jw.write_all(b"REGISTER_GENERAL\n")?;
    read(&mut jr, "GENERAL_BOUND\n")?;
    gw.write_all(b"START\n")?;
    jw.write_all(b"GENERAL_ACK\n")?;
    eprintln!("DDB installed native declaration set: {} classes / {} methods", plan.class_count, plan.method_count);
    for count in 0..=MAX_CALLS {
        let mut buf = [0u8; 80];
        let length = line_into(&mut jr, &mut buf).ok_or("invalid general JNI call line")?;
        let line = &buf[..length];
        if line == b"JVM_DONE" {
            if count == 0 { return Err("no multi-class native call executed".into()); }
            gw.write_all(b"END\n")?;
            read(&mut gr, "GENERAL_END\n")?;
            drop(gw);
            let mut extra = [0u8; 1];
            if gr.read(&mut extra)? != 0 || !guest.0.wait()?.success() {
                return Err("multi-class ARM64 process did not finish cleanly".into());
            }
            jw.write_all(b"INSTALLED_ACK\n")?;
            drop(jw);
            let mut frame = Vec::new();
            jr.take(4097).read_to_end(&mut frame)?;
            if frame.is_empty() || frame.len() > 4096 || !jvm.0.wait()?.success() {
                return Err("multi-class JVM did not complete bounded managed frame".into());
            }
            eprintln!("DDB installed multi-class native session: {count} completed ARM64 calls; managed Canvas output");
            io::stdout().write_all(&frame)?;
            return Ok(());
        }
        if count == MAX_CALLS { return Err("multi-class native call limit exceeded".into()); }
        let mut fields = line.split(|&b| b == b' ');
        if fields.next() != Some(b"JVM_GENERAL_CALL") { return Err("invalid general JNI call".into()); }
        let id = fields.next().and_then(g::index).filter(|&i| i < plan.method_count).ok_or("unadmitted JNI method ID")?;
        let value = fields.next().and_then(g::integer).ok_or("invalid JNI argument")?;
        let method = plan.methods[id];
        if fields.next().is_some() || !g::input_valid(method.signature, value) { return Err("invalid JNI argument".into()); }
        writeln!(gw, "C {id} {value}")?;
        let length = line_into(&mut gr, &mut buf).ok_or("invalid general JNI result line")?;
        let value = buf[..length].strip_prefix(b"GENERAL_RESULT ").and_then(g::integer)
            .filter(|&value| g::result_valid(method.signature, value)).ok_or("invalid general JNI result")?;
        writeln!(jw, "GENERAL_RETURN {value}")?;
    }
    unreachable!()
}
