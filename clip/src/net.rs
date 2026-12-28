//! Bounded HTTPS requests.
use crate::{progress::Progress, Result};
use std::{fs, io::{Read, Write}, path::Path, process::{Command, Stdio}, time::Duration};

/// Only HTTPS, except from this computer itself.
fn local(url: &str) -> bool { url.starts_with("http://127.0.0.1:") }
pub fn check(url: &str) -> Result<()> { if url.starts_with("https://") || local(url) { Ok(()) } else { Err("The source needs an https:// address.".into()) } }

fn agent(url: &str, timeout: Option<u64>) -> Result<ureq::Agent> {
    check(url)?;
    let mut builder = ureq::AgentBuilder::new().https_only(!local(url)).user_agent("amongusclip").timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(30));
    if let Some(seconds) = timeout { builder = builder.timeout(Duration::from_secs(seconds)); }
    Ok(builder.build())
}

/// A file of a release in a private repository, for people whose GitHub program
/// may read it. `target` is a path, or "-" for the output.
fn private(url: &str, target: &std::ffi::OsStr) -> Option<Vec<u8>> {
    let parts: Vec<_> = url.strip_prefix("https://github.com/")?.split('/').collect();
    let (owner, repo, tag, file) = match parts[..] {
        [owner, repo, "releases", "latest", "download", file] => (owner, repo, None, file),
        [owner, repo, "releases", "download", tag, file] => (owner, repo, Some(tag), file),
        _ => return None,
    };
    let done = Command::new("gh").args(["release", "download"]).args(tag).args(["--clobber", "--repo", &format!("{owner}/{repo}"), "--pattern", file, "--output"]).arg(target)
        .env("GH_PROMPT_DISABLED", "1").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    done.status.success().then_some(done.stdout)
}

/// A small file, such as a release feed.
pub fn small(url: &str) -> Result<String> {
    let mut body = String::new();
    let reply = match agent(url, Some(8))?.get(url).call() {
        Err(error @ ureq::Error::Status(404, _)) => return match private(url, "-".as_ref()) { Some(text) => Ok(String::from_utf8(text)?), None => Err(error.into()) },
        reply => reply?,
    };
    reply.into_reader().take(1 << 16).read_to_string(&mut body)?;
    Ok(body)
}

/// The file name a download would have, without downloading it.
pub fn file_name(url: &str) -> Result<String> {
    let reply = agent(url, Some(8))?.head(url).call()?;
    let named = reply.header("content-disposition").and_then(|h| h.split("filename=").nth(1)).map(|n| n.split(';').next().unwrap_or("").trim_matches('"'));
    // Without a given name, the address itself usually ends in one.
    let path = reply.get_url().split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("");
    Ok(named.unwrap_or(path).into())
}

/// Download to `path`, continuing where an earlier attempt stopped.
pub fn download(url: &str, path: &Path, limit: u64, progress: &mut Progress) -> Result<()> {
    let size = || fs::metadata(path).map_or(0, |m| m.len());
    let mut failures = 0;
    loop {
        let have = size();
        let Err(error) = attempt(url, path, have, limit, progress) else { return Ok(()) };
        if matches!(error.downcast_ref(), Some(ureq::Error::Status(404, _))) && private(url, path.as_os_str()).is_some() { return Ok(()); }
        // Give up only when repeated attempts bring nothing new.
        failures = if size() > have { 0 } else { failures + 1 };
        if failures >= 4 { return Err(format!("The download failed: {error}").into()); }
        std::thread::sleep(Duration::from_secs(1 << failures));
    }
}

fn attempt(url: &str, path: &Path, have: u64, limit: u64, progress: &mut Progress) -> Result<()> {
    let mut request = agent(url, None)?.get(url);
    if have > 0 { request = request.set("Range", &format!("bytes={have}-")); }
    let reply = match request.call() {
        Err(ureq::Error::Status(416, reply)) => {
            // Nothing is left to send if the file was already whole.
            if reply.header("content-range").and_then(|r| r.strip_prefix("bytes */")?.parse().ok()) == Some(have) { return Ok(()); }
            fs::remove_file(path)?;
            return Err("the file on the server changed".into());
        }
        reply => reply?,
    };
    let resumed = reply.status() == 206;
    let start = if resumed { have } else { 0 };
    let length: u64 = reply.header("content-length").and_then(|v| v.parse().ok()).ok_or("the server did not say how large the file is")?;
    let total = start.saturating_add(length);
    if total > limit { return Err("the file is too large".into()); }
    let mut file = fs::OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(path)?;
    let mut reader = reply.into_reader().take(length);
    let mut buffer = vec![0; 1 << 18];
    let mut done = start;
    while done < total {
        let n = reader.read(&mut buffer)?;
        if n == 0 { return Err("the connection closed early".into()); }
        file.write_all(&buffer[..n])?;
        done += n as u64;
        progress.part(done, total);
    }
    file.sync_all()?;
    Ok(())
}
