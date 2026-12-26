use ddb_managed_fixture::{admitted_activity, fixture_activity, palette, render};
use std::{env, fs, io, io::Read, path::Path, process::ExitCode};

fn bounded(path: &str, max: u64) -> io::Result<String> {
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "managed fixture input exceeds the limit"));
    }
    String::from_utf8(bytes).map_err(io::Error::other)
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, apk, badging] if cmd == "profile" || cmd == "admitted-profile" => {
            if Path::new(apk).extension().and_then(|s| s.to_str()) != Some("apk") {
                return Err("the managed fixture profile requires a single .apk file".into());
            }
            if fs::metadata(apk)?.len() > 16 * 1024 * 1024 {
                return Err("fixture APK is too large".into());
            }
            let report = droidbridge::inspect(Path::new(apk))?;
            let expected = report.libraries.get(&droidbridge::Abi::Arm64);
            let member = expected.filter(|libs| libs.len() == 1)
                .and_then(|libs| libs.iter().next()).filter(|name| {
                    let b = name.as_bytes();
                    (7..=96).contains(&b.len()) && name.starts_with("lib") && name.ends_with(".so")
                        && b.iter().all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
                });
            if !report.has_dex || report.inspected_apks.len() != 1
                || report.libraries.len() != 1 || member.is_none() || !report.unsupported_abis.is_empty()
                || !report.deferred_apks.is_empty()
            {
                return Err("expected a single authored managed/native fixture APK".into());
            }
            let report = bounded(badging, 16 * 1024)?;
            if cmd == "profile" {
                if member.map(String::as_str) != Some("libddb_fixture_jni.so") {
                    return Err("legacy proof requires its exact fixture native module".into());
                }
                println!("{}", fixture_activity(&report)?);
            } else {
                let (package, component) = admitted_activity(&report)?;
                println!("{package} {component} {}", member.unwrap());
            }
        }
        [cmd, asset] if cmd == "palette" => {
            let text = bounded(asset, 6)?;
            println!("{}", palette(text.as_bytes())?);
        }
        [cmd, commands, out] if cmd == "render" => fs::write(out, render(&bounded(commands, 4096)?)?)?,
        _ => return Err("ddb-managed-fixture profile <APK> <badging> | palette <asset> | render <commands> <PPM>".into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("DDB managed fixture: {error}");
            ExitCode::FAILURE
        }
    }
}
