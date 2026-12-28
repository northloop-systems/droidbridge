//! DroidBridge itself, from its own releases. runtime/ID holds one version.
use crate::{game::recent, private_dir, progress::Progress, update::{unpublished, version, Release}, Result};
use std::{cmp::Reverse, fs, path::{Path, PathBuf}};

const FEED: &str = match option_env!("AMONGUSCLIP_RUNTIME_FEED") { Some(feed) => feed, None => "https://github.com/northloop-systems/droidbridge/releases/latest/download/droidbridge.json" };
/// How this program starts DroidBridge. A release says which way it expects.
const INTERFACE: u64 = 1;

pub struct Runtime { pub version: String, pub dir: PathBuf }

/// The usable versions, newest first.
pub fn installed(data: &Path) -> Vec<Runtime> {
    let mut found: Vec<_> = fs::read_dir(data.join("runtime")).into_iter().flatten().flatten().filter_map(|entry| {
        let dir = entry.path();
        if dir.extension().is_some() || recent(&dir.join("rejected")) { return None; }
        Some(Runtime { version: fs::read_to_string(dir.join("version")).ok()?, dir })
    }).collect();
    found.sort_by_key(|r| Reverse(version(&r.version)));
    found
}

/// Do not use this version, at least for today.
pub fn reject(dir: &Path) -> Result<()> { Ok(fs::write(dir.join("rejected"), "")?) }

fn fetch(data: &Path, have: Option<&Runtime>, progress: &mut Progress) -> Result<()> {
    let found = Release::latest(FEED)?;
    if have.is_some_and(|have| version(&found.version) <= version(&have.version)) { return Ok(()); }
    let root = data.join("runtime");
    let dir = root.join(found.sha256.get(..16).ok_or("bad release")?);
    if dir.exists() { return Ok(()); } // It was rejected.
    if found.interface != INTERFACE { return Err(format!("version {} needs another AmongUsClip", found.version).into()); }
    progress.say(&format!("Downloading DroidBridge {}", found.version));
    private_dir(&root)?;
    let (archive, partial) = (root.join("download.part"), root.join("new.part"));
    found.download(&archive, progress)?;
    if partial.exists() { fs::remove_dir_all(&partial)?; }
    private_dir(&partial)?;
    tar::Archive::new(zstd::Decoder::new(fs::File::open(&archive)?)?).unpack(&partial)?;
    fs::write(partial.join("version"), &found.version)?;
    fs::rename(&partial, &dir)?;
    fs::remove_file(archive)?;
    Ok(())
}

/// The newest DroidBridge that works.
pub fn ensure(data: &Path, look: bool, progress: &mut Progress) -> Result<Runtime> {
    let have = installed(data);
    if look || have.is_empty() {
        match fetch(data, have.first(), progress) {
            Err(error) if have.is_empty() => return Err(format!("DroidBridge could not be downloaded: {error}").into()),
            Err(error) if !unpublished(&*error) => eprintln!("Could not update DroidBridge: {error}"),
            _ => (),
        }
    }
    installed(data).into_iter().next().ok_or("DroidBridge is not installed.".into())
}
