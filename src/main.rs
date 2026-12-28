mod launcher;

use std::{ffi::OsString, io::Write, path::{Path, PathBuf}, process::ExitCode};

use droidbridge::{inspect, launch::assess_application, plan, Plan, RuntimeRequirement};



fn describe(requirement: RuntimeRequirement) -> &'static str {
    match requirement {
        RuntimeRequirement::NativeX86_64 => "native x86_64 instructions",
        RuntimeRequirement::Translate(_) => "arm64-v8a to x86_64 CPU translation",
        RuntimeRequirement::ManagedAndroid => "Android managed runtime",
    }
}

fn run(args: Vec<OsString>, out: &mut impl Write) -> Result<bool, Box<dyn std::error::Error>> {
    let (command, path) = match args.as_slice() {
        [cmd, path] if cmd == "inspect" || cmd == "plan" || cmd == "readiness" =>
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
    if command == "readiness" {
        let assessment = assess_application(&report);
        writeln!(out, "Application launch: BLOCKED (read-only assessment; nothing executed)")?;
        if let Some(requirement) = assessment.requirement {
            writeln!(out, "Inspected CPU requirement: {}", describe(requirement))?;
        }
        if let Some(why) = assessment.unsupported {
            writeln!(out, "Package cannot be classified: {why}")?;
        }
        writeln!(out, "Managed routes: direct DEX or DEX-to-host-JVM, each with verified Android framework/JNI support")?;
        for gate in assessment.blockers {
            writeln!(out, "Blocked: {}", gate.description())?;
        }
        return Ok(false);
    }
    writeln!(out, "Target host: Linux x86_64")?;
    match plan(&report) {
        Plan::Candidate(requirement) => {
            writeln!(out, "Required: {}", describe(requirement))?;
            writeln!(
                out,
                "This classifies CPU requirements only.",
            )?;
            if matches!(requirement, RuntimeRequirement::Translate(_)) {
                writeln!(out, "No Android application translation backend is available in DDB.")?;
                return Ok(false);
            }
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
    let result = if args.first().is_some_and(|a| a == "inspect" || a == "plan" || a == "readiness") {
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
