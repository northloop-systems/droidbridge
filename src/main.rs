#![deny(unsafe_code)] // Except in launcher/pulse.rs.
mod launcher;

use std::{ffi::OsString, io::Write, path::{Path, PathBuf}, process::ExitCode};

use droidbridge::{inspect, plan, Plan, RuntimeRequirement};

fn describe(requirement: RuntimeRequirement) -> &'static str {
    match requirement {
        RuntimeRequirement::NativeX86_64 => "native x86_64 instructions",
        RuntimeRequirement::TranslatedArm64 => "arm64-v8a to x86_64 CPU translation",
        RuntimeRequirement::ManagedAndroid => "Android managed runtime",
    }
}

fn run(args: Vec<OsString>, out: &mut impl Write) -> Result<bool, Box<dyn std::error::Error>> {
    let (command, path) = match args.as_slice() {
        [cmd, path] if cmd == "inspect" || cmd == "plan" =>
            (cmd, PathBuf::from(path)),
        _ => return Err(launcher::HELP.into()),
    };
    let report = inspect(&path)?;
    for entry in &report.inspected_apks {
        writeln!(out, "Inspected APK: {entry:?}")?;
    }
    for entry in &report.deferred_apks {
        writeln!(out, "Deferred APK (not inspected): {entry:?}")?;
    }
    for (abi, names) in &report.libraries {
        for name in names {
            writeln!(out, "Observed native library: {} {name:?}", abi.name())?;
        }
    }
    for abi in &report.unsupported_abis {
        writeln!(out, "Unrecognized native ABI: {abi:?}")?;
    }
    writeln!(out, "DEX entry observed: {}", report.has_dex)?;
    if command == "inspect" {
        return Ok(true);
    }
    writeln!(out, "Target host: Linux x86_64")?;
    match plan(&report) {
        Plan::Candidate(requirement) => {
            writeln!(out, "Required: {}", describe(requirement))?;
            writeln!(out, "This says nothing about which Android services the app needs.")?;
        }
        Plan::ReviewRequired(requirement) => {
            writeln!(out, "Tentative requirement: {}; deferred APKs were not inspected.", describe(requirement))?;
            writeln!(out, "Refused to issue a complete plan. Retain all original splits.")?;
            return Ok(false);
        }
        Plan::Refused(why) => {
            writeln!(out, "Refused: {why}")?;
            return Ok(false);
        }
    }
    Ok(true)
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().collect();
    if args.first().is_some_and(|name| Path::new(name).file_name() == Some("graphics-host".as_ref())) { launcher::graphics_host(); }
    let args = args.get(1..).unwrap_or_default();
    let result = if args.first().is_some_and(|a| a == "inspect" || a == "plan") {
        run(args.to_vec(), &mut std::io::stdout().lock()).map(|complete| if complete { 0 } else { 2 })
    } else {
        let args: Option<Vec<String>> = args.iter().map(|a| a.to_str().map(String::from)).collect();
        args.ok_or_else(|| "arguments must be UTF-8".into()).and_then(|args| launcher::command(&args))
    };
    match result {
        Ok(status) => ExitCode::from(status),
        Err(error) => {
            eprintln!("droidbridge: {error}");
            ExitCode::from(1)
        }
    }
}
