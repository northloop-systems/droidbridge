//! AmongUsClip: fetches DroidBridge and the official Among Us package, prepares
//! the game once and runs it. Neither is part of this program.
mod audio;
mod convert;
mod game;
mod google;
mod menu;
mod net;
mod progress;
mod run;
mod runtime;
mod update;

use progress::Progress;
use std::{env, fs, io, os::unix::fs::{DirBuilderExt, PermissionsExt}, path::{Path, PathBuf}, process::Command};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const HELP: &str = "\
Usage: amongusclip [OPTIONS]        download, update and play Among Us
  --practice          straight into an offline practice match, with a separate save
  --size WIDTHxHEIGHT window size (default 1280x720)
  --file PATH         install this .xapk/.apkm file or folder of APKs instead of downloading
  --source URL        download from here from now on; \"default\" for the usual mirror
  --no-update         do not look for updates this time
  --install           add Among Us to the applications menu and get it ready to play
  --login             sign in to Google again
  --logout            forget the Google account
  --uninstall         delete the game and the menu entry; saves are kept
  --version           print versions";

pub fn private_dir(path: &Path) -> io::Result<()> { fs::DirBuilder::new().recursive(true).mode(0o700).create(path) }
pub fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }

/// The folder for everything this program keeps.
fn data_dir() -> Result<PathBuf> {
    let base = match env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()) {
        Some(base) => base,
        None => PathBuf::from(env::var_os("HOME").ok_or("HOME is not set")?).join(".local/share"),
    };
    let dir = base.join("amongusclip");
    private_dir(&dir)?;
    Ok(dir)
}

/// Programs from the distribution that the runtime needs.
fn requirements() -> Result<()> {
    let path = env::var_os("PATH").unwrap_or_default();
    let has = |name: &str| env::split_paths(&path).any(|d| fs::metadata(d.join(name)).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0));
    for (name, package) in [("bwrap", "bubblewrap"), ("prlimit", "util-linux")] { if !has(name) { return Err(format!("Please install {package}.").into()); } }
    let test = Command::new("bwrap").args(["--unshare-user", "--unshare-net", "--ro-bind", "/", "/", "true"]).output()?;
    if !test.status.success() { return Err(format!("This system does not allow sandboxes: {}", String::from_utf8_lossy(&test.stderr).trim()).into()); }
    Ok(())
}

struct Options { practice: bool, size: (u32, u32), file: Option<PathBuf>, source: Option<String>, look: bool, login: bool, logout: bool, install: bool, uninstall: bool }

fn size(text: &str) -> Option<(u32, u32)> {
    let (width, height) = text.split_once('x')?;
    let size = (width.parse().ok()?, height.parse().ok()?);
    ((320..=7680).contains(&size.0) && (240..=4320).contains(&size.1)).then_some(size)
}

fn parse() -> Result<Options> {
    let mut options = Options { practice: false, size: (1280, 720), file: None, source: None, look: true, login: false, logout: false, install: false, uninstall: false };
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--practice" => options.practice = true,
            "--size" => options.size = size(&value()?).ok_or("--size needs something like 1280x720")?,
            "--file" => options.file = Some(value()?.into()),
            "--source" => options.source = Some(value()?),
            "--no-update" => options.look = false,
            "--login" => options.login = true,
            "--logout" => options.logout = true,
            "--install" => options.install = true,
            "--uninstall" => options.uninstall = true,
            "--version" => {
                println!("AmongUsClip {}", env!("CARGO_PKG_VERSION"));
                if let Some(runtime) = runtime::installed(&data_dir()?).first() { println!("DroidBridge {}", runtime.version); }
                if let Some(game) = game::installed(&data_dir()?).first() { println!("Among Us {}", game.name); }
                std::process::exit(0);
            }
            "--help" | "-h" => { println!("{HELP}"); std::process::exit(0); }
            _ => return Err(format!("Unknown option {arg}\n{HELP}").into()),
        }
    }
    Ok(options)
}

fn start() -> Result<()> {
    let options = parse()?;
    if options.logout {
        google::forget()?;
        println!("Forgotten here. Remove the device at https://myaccount.google.com/device-activity too.");
        return Ok(());
    }
    let data = data_dir()?;
    // One copy at a time: two would share a save and disturb each other's updates.
    let lock = fs::File::create(data.join("lock"))?;
    if lock.try_lock().is_err() { return Err("AmongUsClip is already running.".into()); }
    if options.uninstall {
        for name in ["games", "runtime", "programs"] { if data.join(name).exists() { fs::remove_dir_all(data.join(name))?; } }
        menu::remove(&data)?;
        for name in ["download.part", "download.name", "icon.png"] { if data.join(name).exists() { fs::remove_file(data.join(name))?; } }
        println!("Removed. Your saves are still in {}", data.display());
        return Ok(());
    }
    if let Some(url) = &options.source {
        let path = data.join("source");
        if url != "default" { net::check(url)?; fs::write(path, url)?; } else if path.exists() { fs::remove_file(path)?; }
    }
    let mut progress = Progress::new();
    if options.install { menu::add(&data)?; }
    if options.look { update::program(&data, &lock, &mut progress); }
    requirements()?;
    let mut runtime = runtime::ensure(&data, options.look, &mut progress)?.dir;
    let mut ready = game::ensure(&data, &runtime, options.file.as_deref(), options.look, &mut progress)?;

    if options.install {
        println!("Among Us {} is ready. Start it from the applications menu, or with: amongusclip", ready.name);
        return Ok(());
    }

    let declined = data.join("no-account");
    if !options.practice && (options.login || !google::saved() && !declined.exists()) {
        progress.say("Sign in to Google to play online, or close the window to play without");
        match google::login() {
            Ok(()) => { let _ = fs::remove_file(&declined); }
            Err(error) => { fs::write(&declined, "")?; eprintln!("Not signed in: {error}. Use --login to try again."); }
        }
    }
    let save = data.join(if options.practice { "save-practice" } else { "save" });
    private_dir(&save)?;
    let log = data.join("last-crash.log");
    loop {
        progress.say(&format!("Starting Among Us {}", ready.name));
        progress.hide();
        let begin = std::time::Instant::now();
        let session = run::Session { runtime: &runtime, apks: &ready.apks, game: &ready.prepared, save: &save, log: &log, practice: options.practice, size: options.size };
        // Only blame an update: something must have worked before it.
        let early = |ready: &game::Ready| begin.elapsed().as_secs() < 60 && !ready.proven();
        let older = runtime::installed(&data).into_iter().map(|r| r.dir).find(|dir| *dir != runtime);
        match session.play()? {
            run::End::Closed => {
                if begin.elapsed().as_secs() >= 60 { game::tidy(&data, &ready, &runtime)?; }
                return Ok(());
            }
            // Something new that does not even start: go back to the one before,
            // first of DroidBridge, then of the game.
            run::End::Crashed if early(&ready) && older.is_some() => {
                eprintln!("The new DroidBridge does not start Among Us. Using the previous one for now.");
                runtime::reject(&runtime)?;
                runtime = older.unwrap_or_default();
                ready = game::ensure(&data, &runtime, None, false, &mut progress)?;
            }
            run::End::Crashed if early(&ready) && game::installed(&data).len() > 1 => {
                ready.reject()?;
                eprintln!("Among Us {} does not start with this AmongUsClip.", ready.name);
                ready = game::ensure(&data, &runtime, None, false, &mut progress).map_err(|e| format!("{e} Details: {}", log.display()))?;
            }
            run::End::Crashed => return Err(format!("Among Us stopped unexpectedly. Details: {}", log.display()).into()),
        }
    }
}

fn main() {
    let name = env::args_os().next().map(PathBuf::from).unwrap_or_default();
    if name.file_name() == Some("graphics-host".as_ref()) { eprintln!("{}", run::graphics_host()); std::process::exit(1); }
    let result = if env::args_os().nth(1).is_some_and(|a| a == "__google-window") {
        if let Err(error) = google::window() { eprintln!("{error}"); std::process::exit(1); }
        return;
    } else { start() };
    if let Err(error) = result { progress::fail(&error.to_string()); std::process::exit(1); }
}
