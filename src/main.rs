use std::{ffi::OsString, io::Write, path::PathBuf, process::ExitCode};

use droidbridge::{check_component_layout, inspect, plan, Plan, ARM64_COMPONENT, DROIDUIN_SOURCE, DROIDUIN_VERSION};

const USAGE: &str = "Usage: droidbridge inspect <APK bundle> | droidbridge plan <APK bundle> [--component <directory>]";

fn run(args: Vec<OsString>, out: &mut impl Write) -> Result<bool, Box<dyn std::error::Error>> {
    let (is_plan, path, component) = match args.as_slice() {
        [cmd, path] if cmd == "inspect" => (false, PathBuf::from(path), None),
        [cmd, path] if cmd == "plan" => (true, PathBuf::from(path), None),
        [cmd, path, opt, dir] if cmd == "plan" && opt == "--component" => (
            true, PathBuf::from(path), Some(PathBuf::from(dir))
        ),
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
    writeln!(out, "Adapter target: Droiduin {DROIDUIN_VERSION} ({DROIDUIN_SOURCE}), Linux x86_64")?;
    let local_bridge = if let Some(path) = component {
        check_component_layout(&path)?;
        writeln!(out, "Component layout present: {ARM64_COMPONENT} (not authenticated or executed)")?;
        true
    } else {
        false
    };
    let choice = match plan(&report, local_bridge) {
        Plan::NativeX86_64 => "native x86_64",
        Plan::Arm64Bridge => "ARM64 through Droiduin/Digitalis",
        Plan::ManagedOnly => "managed code through Droiduin",
        Plan::ReviewRequired(kind) => {
            writeln!(out, "Tentative ABI: {kind}; deferred APKs were not checked for native libraries.")?;
            writeln!(out, "Refused to issue a complete plan. Retain all original splits.")?;
            return Ok(false);
        }
        Plan::Refused(why) => {
            writeln!(out, "Refused: {why}")?;
            return Ok(false);
        }
    };
    writeln!(out, "Planned, not launched: {choice}")?;
    writeln!(out, "Android signatures, loader dependencies and runtime compatibility have not been verified.")?;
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
