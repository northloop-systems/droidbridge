//! Signed releases, and updates of AmongUsClip itself. A release feed is a small
//! JSON file with a detached Ed25519 signature next to it (its address + ".sig",
//! in hex):
//!   {"version": "0.2.0", "url": "https://...", "sha256": "..."}
//! A newer program is kept in the data folder and started instead of this one,
//! so updating needs no administrator rights.
use crate::{hex, net, private_dir, progress::Progress, Result};
use ed25519_dalek::{Signature, VerifyingKey};
use sha2::Digest;
use std::{env, fs, os::unix::{fs::PermissionsExt, process::CommandExt}, path::{Path, PathBuf}, process::Command};

// The variables are for test builds.
const FEED: &str = match option_env!("AMONGUSCLIP_FEED") { Some(feed) => feed, None => "https://github.com/northloop-systems/amongusclip/releases/latest/download/amongusclip.json" };
/// The public half of the release key.
const KEY: &str = match option_env!("AMONGUSCLIP_KEY") { Some(key) => key, None => "e311634386907f0fe98ed0cd2708ab475df88598485737ac93f42e585cb8d259" };
const MINE: &str = env!("CARGO_PKG_VERSION");

pub fn version(text: &str) -> Option<Vec<u64>> { text.split('.').map(|n| n.parse().ok()).collect() }

fn bytes<const N: usize>(text: &str) -> Option<[u8; N]> {
    let text = text.trim();
    if text.len() != N * 2 || !text.is_ascii() { return None; }
    let mut out = [0; N];
    for (i, byte) in out.iter_mut().enumerate() { *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?; }
    Some(out)
}

pub struct Release { pub version: String, pub sha256: String, url: String, /** What a launcher must understand to use it. */ pub interface: u64 }

fn release(feed: &str, signature: &str, key: &str) -> Result<Release> {
    let key = VerifyingKey::from_bytes(&bytes(key).ok_or("bad update key")?)?;
    key.verify_strict(feed.as_bytes(), &Signature::from_bytes(&bytes(signature).ok_or("bad update signature")?))?;
    let json: serde_json::Value = serde_json::from_str(feed)?;
    let text = |name: &str| json[name].as_str().map(String::from).ok_or(format!("the update feed lacks {name}"));
    let release = Release { version: text("version")?, url: text("url")?, sha256: text("sha256")?.to_lowercase(), interface: json["interface"].as_u64().unwrap_or(0) };
    version(&release.version).ok_or("bad version in the update feed")?;
    Ok(release)
}

impl Release {
    pub fn latest(feed: &str) -> Result<Self> { release(&net::small(feed)?, &net::small(&format!("{feed}.sig"))?, KEY) }
    /// Download it to `path`, replacing what is there.
    pub fn download(&self, path: &Path, progress: &mut Progress) -> Result<()> {
        let _ = fs::remove_file(path);
        net::download(&self.url, path, 1 << 30, progress)?;
        if hex(&sha2::Sha256::digest(fs::read(path)?)) != self.sha256 { return Err("the download is damaged".into()); }
        Ok(())
    }
}

/// Whether the error only means that nothing is published, or not to everyone.
pub fn unpublished(error: &(dyn std::error::Error + 'static)) -> bool { matches!(error.downcast_ref(), Some(ureq::Error::Status(404, _))) }

/// The newest downloaded program that is newer than this one.
fn downloaded(folder: &Path) -> Option<(Vec<u64>, PathBuf)> {
    let mine = version(MINE)?;
    fs::read_dir(folder).ok()?.flatten().filter_map(|e| Some((version(e.file_name().to_str()?)?, e.path()))).filter(|(v, _)| *v > mine).max()
}

fn fetch(folder: &Path, progress: &mut Progress) -> Result<()> {
    let found = Release::latest(FEED)?;
    if version(&found.version) <= downloaded(folder).map(|d| d.0).or_else(|| version(MINE)) { return Ok(()); }
    progress.say(&format!("Updating AmongUsClip to {}", found.version));
    private_dir(folder)?;
    let partial = folder.join("new.part");
    found.download(&partial, progress)?;
    fs::set_permissions(&partial, fs::Permissions::from_mode(0o700))?;
    // Only a program that runs on this system may take over.
    if !Command::new(&partial).arg("--help").output()?.status.success() { return Err("the new version does not run on this system".into()); }
    let old: Vec<_> = fs::read_dir(folder)?.flatten().map(|e| e.path()).filter(|p| *p != partial).collect();
    fs::rename(&partial, folder.join(&found.version))?;
    for path in old { let _ = fs::remove_file(path); }
    Ok(())
}

/// Get and start a newer version, if there is one. Problems never stop the game.
pub fn program(data: &Path, lock: &fs::File, progress: &mut Progress) {
    let folder = data.join("programs");
    match fetch(&folder, progress) {
        Err(error) if !unpublished(&*error) => eprintln!("Could not update AmongUsClip: {error}"),
        _ => (),
    }
    if let Some((_, newer)) = downloaded(&folder) {
        let _ = lock.unlock();
        progress.hide();
        // Only returns if it could not start; then this version carries on.
        let error = Command::new(newer).args(env::args_os().skip(1)).exec();
        eprintln!("Could not start the new AmongUsClip: {error}");
        let _ = lock.lock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn only_signed_feeds_count() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let public = hex(key.verifying_key().as_bytes());
        let feed = r#"{"version":"1.2.3","url":"https://x/y","sha256":"00"}"#;
        let signature = hex(&key.sign(feed.as_bytes()).to_bytes());
        assert_eq!(release(feed, &signature, &public).unwrap().version, "1.2.3");
        assert!(release(&feed.replace("1.2.3", "1.2.4"), &signature, &public).is_err());
        assert!(release(feed, &signature, &hex(SigningKey::from_bytes(&[8; 32]).verifying_key().as_bytes())).is_err());
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(version("2026.12.1") > version("2026.9.30"));
        assert!(version("0.10.0") > version("0.9.9"));
        assert_eq!(version("1.x"), None);
    }
}
