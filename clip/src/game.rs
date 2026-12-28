//! The Among Us package: where it comes from, whether it is genuine, and the
//! prepared copies of it. Trust comes from Innersloth's signature on every APK,
//! not from the site that served it.
use crate::{convert, net, private_dir, progress::Progress, update::version, Result};
use std::{fs, io::{self, Read}, path::{Path, PathBuf}, time::Duration};

const MIRROR: &str = "https://d.apkpure.com/b/XAPK/com.innersloth.spacemafia?version=latest";
const LARGEST: u64 = 1700 << 20;

/// games/CODE holds the APKs and `name`; games/CODE/RUNTIME is prepared from them.
pub struct Game { pub code: u64, pub name: String, dir: PathBuf }
pub struct Ready { pub name: String, pub apks: PathBuf, pub prepared: PathBuf }

impl Ready {
    /// Whether this copy has been played before.
    pub fn proven(&self) -> bool { self.prepared.join("played").exists() }
    /// Do not use this copy again with this runtime, at least for today.
    pub fn reject(&self) -> Result<()> { Ok(fs::write(self.prepared.join("rejected"), "")?) }
}

/// Whether the file was written in the last day.
pub fn recent(path: &Path) -> bool { fs::metadata(path).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e < Duration::from_secs(24 * 3600))) }

/// The installed versions, newest first.
pub fn installed(data: &Path) -> Vec<Game> {
    let mut games: Vec<_> = fs::read_dir(data.join("games")).into_iter().flatten().flatten().filter_map(|entry| {
        let code = entry.file_name().to_str()?.parse().ok()?;
        Some(Game { code, name: fs::read_to_string(entry.path().join("name")).ok()?, dir: entry.path() })
    }).collect();
    games.sort_by_key(|g| std::cmp::Reverse(g.code));
    games
}

/// The version in a file name such as Among+Us_2026.12.1_APKPure.xapk.
fn offered(name: &str) -> Option<&str> { name.split(['_', '-', '+']).find(|part| part.contains('.') && version(part).is_some()) }

/// What a bundle calls an APK, in this program's terms.
fn role(name: &str) -> Option<&'static str> {
    let name = name.rsplit('/').next()?.strip_suffix(".apk")?;
    match name.strip_prefix("split_").unwrap_or(name) {
        "base" | convert::PACKAGE => Some(convert::APKS[0]),
        "config.arm64_v8a" => Some(convert::APKS[1]),
        "UnityDataAssetPack" => Some(convert::APKS[2]),
        _ => None, // Languages and screen densities, which this runtime does not use.
    }
}

/// Take the needed APKs out of a bundle file or a folder.
fn unpack(source: &Path, into: &Path, progress: &mut Progress) -> Result<()> {
    let mut save = |name: &str, size: u64, reader: &mut dyn Read| -> Result<u32> {
        let Some(role) = role(name) else { return Ok(0) };
        if size > LARGEST { return Err("the package is too large".into()); }
        let mut out = fs::File::create_new(into.join(role))?;
        let (mut buffer, mut done) = (vec![0; 1 << 20], 0);
        let mut reader = reader.take(size);
        loop {
            let n = reader.read(&mut buffer)?;
            if n == 0 { break; }
            io::Write::write_all(&mut out, &buffer[..n])?;
            done += n as u64;
            progress.part(done, size);
        }
        if done != size { return Err("the package is damaged".into()); }
        Ok(1)
    };
    let mut found = 0;
    if source.is_dir() {
        for entry in fs::read_dir(source)?.flatten() {
            if let Some(name) = entry.file_name().to_str() { found += save(name, entry.metadata()?.len(), &mut fs::File::open(entry.path())?)?; }
        }
    } else {
        let file = fs::File::open(source).map_err(|e| format!("{}: {e}", source.display()))?;
        let mut bundle = zip::ZipArchive::new(io::BufReader::new(file)).map_err(|e| format!("not an Among Us bundle: {e}"))?;
        for index in 0..bundle.len() {
            let mut member = bundle.by_index(index)?;
            let (name, size) = (member.name().to_string(), member.size());
            found += save(&name, size, &mut member)?;
        }
    }
    if found != 3 { return Err("this is not a complete Among Us package for ARM64 phones".into()); }
    Ok(())
}

/// Unpack a bundle, check its signatures, and file it under its version.
fn install(data: &Path, runtime: &Path, source: &Path, progress: &mut Progress) -> Result<Game> {
    let partial = data.join("games/new.part");
    let clear = || if partial.exists() { fs::remove_dir_all(&partial) } else { Ok(()) };
    clear()?;
    private_dir(&partial)?;
    progress.say("Unpacking the game");
    let checked = unpack(source, &partial, progress).and_then(|()| {
        progress.say("Checking that it is the real Among Us");
        convert::verify(runtime, &partial)
    });
    let (code, name) = match checked { Ok(found) => found, Err(error) => { clear()?; return Err(format!("The package was not installed: {error}.").into()); } };
    fs::write(partial.join("name"), &name)?;
    let dir = data.join("games").join(code.to_string());
    if dir.exists() { fs::remove_dir_all(&dir)?; }
    fs::rename(&partial, &dir)?;
    Ok(Game { code, name, dir })
}

fn prepare(game: &Game, runtime: &Path, progress: &mut Progress) -> Result<Ready> {
    let prepared = game.dir.join(runtime.file_name().ok_or("no runtime")?);
    if recent(&prepared.join("rejected")) { return Err(format!("Among Us {} does not start with this AmongUsClip; it may need a newer one.", game.name).into()); }
    if !prepared.is_dir() {
        progress.say(&format!("Preparing Among Us {}", game.name));
        let partial = game.dir.join("new.part");
        if partial.exists() { fs::remove_dir_all(&partial)?; }
        convert::convert(runtime, &game.dir, &partial, progress).map_err(|e| format!("Among Us {} could not be prepared: {e}", game.name))?;
        fs::rename(&partial, &prepared)?;
    }
    Ok(Ready { name: game.name.clone(), apks: game.dir.clone(), prepared })
}

/// Download the source's version if it is newer than `have`.
fn download(data: &Path, runtime: &Path, have: Option<&Game>, progress: &mut Progress) -> Result<()> {
    let source = fs::read_to_string(data.join("source")).ok().map(|s| s.trim().to_string());
    let source = source.as_deref().filter(|s| !s.is_empty()).unwrap_or(MIRROR);
    let name = net::file_name(source).map_err(|e| format!("The download site did not answer: {e}"))?;
    let wanted = format!("{source}\n{name}");
    let seen = data.join("games/seen");
    if let Some(have) = have {
        if offered(&name).is_some_and(|new| version(new) <= version(&have.name)) { return Ok(()); }
        // It was not newer after all, or not genuine. Try the same one again tomorrow.
        if recent(&seen) && fs::read_to_string(&seen).is_ok_and(|s| s == wanted) { return Ok(()); }
    }
    // An unfinished download only continues if it was of the same file.
    let (file, label) = (data.join("download.part"), data.join("download.name"));
    if fs::read_to_string(&label).ok().as_ref() != Some(&wanted) { let _ = fs::remove_file(&file); fs::write(&label, &wanted)?; }
    progress.say(&format!("Downloading Among Us {}", offered(&name).unwrap_or("")));
    net::download(source, &file, LARGEST, progress)?;
    let installed = install(data, runtime, &file, progress);
    let _ = fs::remove_file(&file);
    let _ = fs::remove_file(&label);
    fs::write(seen, wanted)?;
    installed.map(|_| ())
}

/// A game that is ready to run: the newest one that works.
pub fn ensure(data: &Path, runtime: &Path, file: Option<&Path>, look: bool, progress: &mut Progress) -> Result<Ready> {
    private_dir(&data.join("games"))?;
    if let Some(file) = file { return prepare(&install(data, runtime, file, progress)?, runtime, progress); }
    let games = installed(data);
    if look || games.is_empty() {
        progress.say("Looking for a new Among Us");
        match download(data, runtime, games.first(), progress) {
            Err(error) if games.is_empty() => return Err(error),
            Err(error) => eprintln!("Could not update Among Us: {error}"),
            Ok(()) => (),
        }
    }
    let mut problem = None;
    for game in installed(data) {
        match prepare(&game, runtime, progress) {
            Ok(ready) => {
                if let Some(problem) = problem { eprintln!("{problem}\nUsing {} for now.", ready.name); }
                if let Ok(icon) = convert::icon(&ready.apks) { fs::write(data.join("icon.png"), icon)?; }
                return Ok(ready);
            }
            Err(error) => problem = problem.or(Some(error)),
        }
    }
    Err(problem.unwrap_or("Among Us is not installed.".into()))
}

/// This copy works, so older versions and runtimes can go.
pub fn tidy(data: &Path, ready: &Ready, runtime: &Path) -> Result<()> {
    fs::write(ready.prepared.join("played"), "")?;
    let playing = installed(data).into_iter().find(|g| g.dir == ready.apks).map_or(0, |g| g.code);
    for game in installed(data) { if game.code < playing { fs::remove_dir_all(game.dir)?; } }
    for keep in [ready.prepared.as_path(), runtime] {
        for entry in fs::read_dir(keep.parent().ok_or("no folder")?)?.flatten() {
            // One that was rejected today stays, so that it is not fetched again.
            if entry.path() != keep && entry.path().is_dir() && !recent(&entry.path().join("rejected")) { fs::remove_dir_all(entry.path())?; }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_versions_from_file_names() {
        assert_eq!(offered("Among+Us_2026.12.1_APKPure.xapk"), Some("2026.12.1"));
        assert_eq!(offered("com.innersloth.spacemafia_2026.12.1-7794_1arch.apkm"), Some("2026.12.1"));
        assert_eq!(offered("game.xapk"), None);
    }

    #[test]
    fn knows_the_needed_members() {
        for name in ["base.apk", "com.innersloth.spacemafia.apk"] { assert_eq!(role(name), Some("base.apk")); }
        for name in ["split_config.arm64_v8a.apk", "config.arm64_v8a.apk"] { assert_eq!(role(name), Some("split_config.arm64_v8a.apk")); }
        assert_eq!(role("config.en.apk"), None);
        assert_eq!(role("icon.png"), None);
    }

    #[test]
    fn refuses_an_incomplete_bundle() {
        let dir = std::env::temp_dir().join(format!("amongusclip-test-{}", std::process::id()));
        fs::create_dir_all(dir.join("out")).unwrap();
        fs::write(dir.join("base.apk"), b"x").unwrap();
        assert!(unpack(&dir, &dir.join("out"), &mut Progress::new()).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
