//! Unpacks, prepares and runs an Android app. This needs bin/droidbridge of a
//! built runtime, and uses the files around it. It knows no particular app; what
//! one needs beyond Android, its launcher says with options.
mod audio;
mod patch;
mod prepare;
mod run;

use std::{env, fs, io::{self, Read}, os::unix::fs::{DirBuilderExt, PermissionsExt}, path::{Path, PathBuf}, process::Command};

pub(crate) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub(crate) const HELP: &str = "\
Usage: droidbridge open FILE [RUN OPTIONS]    unpack, prepare and run an app, and keep it for next time
       droidbridge unpack FILE APKS           take the APKs this computer needs out of an .apk, .apkm, .apks or
                                              .xapk file or a folder, check their signatures and print whose they are
       droidbridge prepare APKS APP           make unpacked APKs ready to run, in a new folder
       droidbridge patch APKS PATCHED PATCH...
                                              apply file patches to unpacked APKs, in a new folder to prepare
       droidbridge run APP [RUN OPTIONS]      run a prepared app
Run options:
  --size WIDTHxHEIGHT    window size (default 1280x720)
  --title TEXT           name of the window and of the sound (default: the package name)
  --save FOLDER          where the app keeps its files (default: next to the prepared app)
  --host NAME            let the app reach this server; repeat for more. Without one it has no network
  --activity CLASS       start this activity instead of the one in the manifest
  --skip-library NAME    ignore the app's request to load this library, which its engine opens itself
  --patch FILE           a patch for the app; see docs/patches.md. A library (.so) is loaded into the running
                         app. With `open` it can also be a file patch, and there can be more of those
  --option NAME          a setting for the patch
  --google FILE          wait for this file and move it to the app as its Google Play Games sign-in; a new one replaces it
  --log FILE             write what happened here if the app crashes
Making a file patch:
       droidbridge extract APKS FOLDER        copy all files of the unpacked APKs to a new folder, to change there
       droidbridge diff APKS FOLDER PATCH     write the changes in that folder as a patch
Only looking at a file, without running anything:
       droidbridge inspect|plan|readiness FILE
With DDB_HIDDEN set there is no window and no sound.
Exit status: 0 closed by the user, 3 the app crashed, 1 anything else.";

fn private_dir(path: &Path) -> io::Result<()> { fs::DirBuilder::new().recursive(true).mode(0o700).create(path) }

/// The folder that holds bin/droidbridge, runtime, java and the rest.
fn runtime() -> Result<PathBuf> {
    let program = env::current_exe()?;
    let root = program.parent().and_then(Path::parent).ok_or("no folder")?;
    if !root.join("runtime/supervisor").exists() { return Err("this program only works inside DroidBridge's runtime folder".into()); }
    Ok(root.into())
}

/// Programs from the distribution that this one needs.
fn requirements() -> Result<()> {
    let path = env::var_os("PATH").unwrap_or_default();
    let has = |name: &str| env::split_paths(&path).any(|d| fs::metadata(d.join(name)).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0));
    for (name, package) in [("bwrap", "bubblewrap"), ("prlimit", "util-linux")] { if !has(name) { return Err(format!("Please install {package}.").into()); } }
    let test = Command::new("bwrap").args(["--unshare-user", "--unshare-net", "--ro-bind", "/", "/", "true"]).output()?;
    if !test.status.success() { return Err(format!("This system does not allow sandboxes: {}", String::from_utf8_lossy(&test.stderr).trim()).into()); }
    Ok(())
}

fn size(text: &str) -> Option<(u32, u32)> {
    let (width, height) = text.split_once('x')?;
    let size = (width.parse().ok()?, height.parse().ok()?);
    ((320..=4096).contains(&size.0) && (240..=4096).contains(&size.1)).then_some(size)
}

fn options(mut args: impl Iterator<Item = String>) -> Result<run::Options> {
    let mut options = run::Options { size: (1280, 720), ..Default::default() };
    while let Some(arg) = args.next() {
        let value = args.next().ok_or(format!("{arg} needs a value"))?;
        let plain = |text: String| if !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_$".contains(&b)) { Ok(text) } else { Err(format!("bad value for {arg}")) };
        match arg.as_str() {
            "--size" => options.size = size(&value).ok_or("--size needs something like 1280x720")?,
            "--title" => options.title = Some(value),
            "--save" => options.save = Some(value.into()),
            "--host" => options.hosts.push(plain(value)?),
            "--activity" => options.activity = Some(plain(value)?),
            "--skip-library" => options.skip.push(plain(value)?),
            "--patch" => {
                let mut magic = [0; 4];
                fs::File::open(&value).and_then(|mut f| f.read_exact(&mut magic)).map_err(|e| format!("{value}: {e}"))?;
                match &magic {
                    b"PK\x03\x04" => options.files.push(value.into()),
                    b"\x7fELF" if options.patch.is_none() => options.patch = Some(value.into()),
                    b"\x7fELF" => return Err("only one patch can be a library".into()),
                    _ => return Err(format!("{value} is not a patch").into()),
                }
            }
            "--option" => options.options.push(plain(value)?),
            "--google" => options.google = Some(value.into()),
            "--log" => options.log = Some(value.into()),
            _ => return Err(format!("Unknown option {arg}\n{HELP}").into()),
        }
    }
    Ok(options)
}

/// Unpack, patch and prepare a file unless that is there already.
fn install(runtime: &Path, file: &Path, patches: &[PathBuf]) -> Result<PathBuf> {
    let base = match env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()) {
        Some(base) => base,
        None => PathBuf::from(env::var_os("HOME").ok_or("HOME is not set")?).join(".local/share"),
    }.join("droidbridge");
    private_dir(&base)?;
    let partial = base.join(format!("new.{}", std::process::id()));
    let made = (|| {
        println!("Unpacking");
        let app = prepare::unpack(runtime, file, &partial.join("apks"))?;
        // Another signer is another app, whatever it calls itself.
        let folder = base.join(format!("{}-{}", app.package, &app.signer[..16]));
        private_dir(&folder)?;
        let done = folder.join(if patches.is_empty() { app.code.to_string() } else { format!("{}-{}", app.code, patch::identity(patches)?) });
        if !done.exists() {
            let mut apks = partial.join("apks");
            if !patches.is_empty() {
                println!("Patching");
                patch::apply(runtime, &apks, patches, &partial.join("patched"))?;
                apks = partial.join("patched");
            }
            prepare::prepare(runtime, &apks, &partial.join("app"))?;
            fs::rename(partial.join("app"), &done)?;
        }
        Ok(done)
    })();
    let _ = fs::remove_dir_all(&partial);
    made
}

/// Run a command. Returns the exit status.
pub(crate) fn command(args: &[String]) -> Result<u8> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let begin = || { requirements()?; runtime() };
    let play = |runtime: &Path, app: &Path, options: &run::Options| Ok(match run::play(runtime, app, options)? { run::End::Closed => 0, run::End::Crashed => 3 });
    match words[..] {
        ["open", file, ..] => { let runtime = begin()?; let options = options(args[2..].iter().cloned())?; let app = install(&runtime, Path::new(file), &options.files)?; play(&runtime, &app, &options) }
        ["run", app, ..] => {
            let options = options(args[2..].iter().cloned())?;
            if !options.files.is_empty() { return Err("apply file patches with `droidbridge patch` before preparing the app".into()); }
            play(&begin()?, &fs::canonicalize(app)?, &options)
        }
        ["patch", apks, out, _, ..] => { patch::apply(&begin()?, &fs::canonicalize(apks)?, &args[3..].iter().map(PathBuf::from).collect::<Vec<_>>(), &std::path::absolute(out)?)?; Ok(0) }
        ["extract", apks, folder] => { patch::extract(Path::new(apks), Path::new(folder))?; Ok(0) }
        ["diff", apks, folder, out] => { patch::create(Path::new(apks), Path::new(folder), Path::new(out))?; Ok(0) }
        ["unpack", file, apks] => { print!("{}", prepare::unpack(&begin()?, Path::new(file), Path::new(apks))?.text()); Ok(0) }
        ["prepare", apks, app] => { prepare::prepare(&begin()?, &fs::canonicalize(apks)?, &std::path::absolute(app)?)?; Ok(0) }
        ["--version"] => { println!("DroidBridge {}", env!("CARGO_PKG_VERSION")); Ok(0) }
        ["--help" | "-h"] => { println!("{HELP}"); Ok(0) }
        _ => Err(HELP.into()),
    }
}
/// The bridge starts this program by this name to draw one picture.
pub(crate) fn graphics_host() -> ! { eprintln!("{}", run::graphics_host()); std::process::exit(1); }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_checked() {
        let parse = |words: &[&str]| options(words.iter().map(|w| w.to_string()));
        let good = parse(&["--size", "800x600", "--host", "a.example", "--host", "b.example", "--option", "x"]).unwrap();
        assert_eq!((good.size, good.hosts.len(), good.options.len()), ((800, 600), 2, 1));
        for bad in [&["--size", "9x9"][..], &["--host", "a b"], &["--option", "../x"], &["--host"], &["--nothing", "x"]] { assert!(parse(bad).is_err()); }
    }
}
