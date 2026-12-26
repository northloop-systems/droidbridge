use std::{ffi::OsString, io::Write, path::PathBuf, process::ExitCode};

use droidbridge::{inspect, plan, Plan, RuntimeRequirement};

const USAGE: &str = "Usage: droidbridge inspect <APK bundle> | droidbridge plan <APK bundle>";

fn describe(requirement: RuntimeRequirement) -> &'static str {
    match requirement {
        RuntimeRequirement::NativeX86_64 => "native x86_64 instructions",
        RuntimeRequirement::Translate(_) => "arm64-v8a to x86_64 CPU translation",
        RuntimeRequirement::ManagedAndroid => "Android managed runtime",
    }
}

fn run(args: Vec<OsString>, out: &mut impl Write) -> Result<bool, Box<dyn std::error::Error>> {
    let (is_plan, path) = match args.as_slice() {
        [cmd, path] if cmd == "inspect" => (false, PathBuf::from(path)),
        [cmd, path] if cmd == "plan" => (true, PathBuf::from(path)),
        _ => return Err(USAGE.into()),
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
    if !is_plan {
        return Ok(true);
    }
    writeln!(out, "Target host: Linux x86_64")?;
    match plan(&report) {
        Plan::Candidate(requirement) => {
            writeln!(out, "Required: {}", describe(requirement))?;
            writeln!(
                out,
                "This classifies CPU requirements only. DDB cannot install or run Android apps yet.",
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
    match run(std::env::args_os().skip(1).collect(), &mut std::io::stdout().lock()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(2),
        Err(error) => {
            eprintln!("droidbridge: {error}");
            ExitCode::from(1)
        }
    }
}
