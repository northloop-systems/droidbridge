//! Plays the app's sound. The app is not trusted: it sends only a format and
//! samples, both checked here. A block is three little-endian 32-bit numbers
//! (rate, channels, bytes) and 16-bit samples. Files that appear in the live
//! folder are requests from the window.
use super::{pulse, Result};
use rustix::{event::{poll, PollFd, PollFlags, Timespec}, fs::OFlags, pipe::fcntl_setpipe_size};
use std::{fs, io::{Read, Write}, os::unix::fs::OpenOptionsExt, path::{Path, PathBuf}, process::{Child, Command, Stdio}, time::{Duration, Instant}};

const LONGEST: usize = 1 << 16;
const QUIET: u32 = 20; // Percent of full volume, until the user changes it.

fn config() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    base.join("droidbridge")
}
fn setting(name: &str) -> String { fs::read_to_string(config().join(name)).unwrap_or_default().trim().into() }
fn save(name: &str, value: &str) -> Result<()> {
    super::private_dir(&config())?;
    let new = config().join(format!("{name}.new"));
    fs::write(&new, format!("{value}\n"))?;
    fs::rename(new, config().join(name))?;
    Ok(())
}

/// Plays on the chosen device. If that fails, it is tried again later.
struct Speaker { title: String, library: pulse::Library, stream: Option<pulse::Stream>, key: (u32, u32, String), retry: Instant }

impl Speaker {
    fn load(title: &str) -> Option<Self> {
        Some(Self { title: title.into(), library: pulse::Library::load()?, stream: None, key: Default::default(), retry: Instant::now() })
    }

    fn open(&mut self, log: &mut fs::File) {
        let (rate, channels, device) = &self.key;
        for name in [Some(device.as_str()).filter(|d| !d.is_empty()), None] {
            let opened = self.library.open(&self.title, name, *rate, *channels as u8);
            let name = name.unwrap_or("the default device");
            match opened {
                Ok(stream) => { let _ = writeln!(log, "playing {rate} Hz, {channels} channels on {name}"); self.stream = Some(stream); return; }
                Err(error) => { let _ = writeln!(log, "cannot open {name}: error {error}"); }
            }
        }
        self.retry = Instant::now() + Duration::from_secs(2);
    }

    fn play(&mut self, key: (u32, u32, String), data: &[u8], log: &mut fs::File) {
        if self.key != key { self.stream = None; self.key = key; self.retry = Instant::now(); }
        if self.stream.is_none() && Instant::now() >= self.retry { self.open(log); }
        match &mut self.stream {
            None => std::thread::sleep(length(self.key.0, self.key.1, data.len())),
            Some(stream) => if !stream.play(data) {
                let _ = writeln!(log, "the audio server ended the stream");
                self.stream = None;
            }
        }
    }
}

fn length(rate: u32, channels: u32, bytes: usize) -> Duration { Duration::from_secs_f64(bytes as f64 / f64::from(rate * channels * 2)) }

/// Squared, because hearing is not linear.
fn scale(data: &mut [u8], percent: u32) {
    let gain = (percent as f32 / 100.0).powi(2);
    for sample in data.chunks_exact_mut(2) {
        let value = (f32::from(i16::from_le_bytes([sample[0], sample[1]])) * gain) as i16;
        sample.copy_from_slice(&value.to_le_bytes());
    }
}

/// Open a list of output devices. Its output is the choice.
fn choose(title: &str) -> Result<Child> {
    let list = Command::new("pactl").args(["list", "sinks"]).env("LC_ALL", "C.UTF-8").stderr(Stdio::null()).output()?;
    let text = String::from_utf8_lossy(&list.stdout);
    let mut rows = vec![("default", "System default")];
    let mut name = "";
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("\tName: ") { name = value; }
        if let Some(value) = line.strip_prefix("\tDescription: ") { rows.push((name, value)); }
    }
    let now = setting("audio-device");
    let now = if rows.iter().any(|r| r.0 == now) { now.as_str() } else { "default" };
    let mut command = Command::new("zenity");
    command.args(["--list", "--radiolist", &format!("--title={title} sound"), "--text=Play the app's sound on:", "--column=", "--column=Name", "--column=Device",
        "--hide-column=2", "--print-column=2", "--width=480", "--height=460", "--"]);
    for (name, label) in &rows { command.args([if *name == now { "TRUE" } else { "FALSE" }, name, label]); }
    Ok(command.stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?)
}

/// The block at the start of `data`: rate, channels and size, if it is all there.
fn block(data: &[u8]) -> Result<Option<(u32, u32, usize)>> {
    if data.len() < 12 { return Ok(None); }
    let number = |at: usize| u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
    let (rate, channels, size) = (number(0), number(4), number(8) as usize);
    if !(8000..=192000).contains(&rate) || !(1..=8).contains(&channels) || size == 0 || size > LONGEST || size % (2 * channels as usize) != 0 { return Err("bad audio block".into()); }
    Ok((data.len() >= 12 + size).then_some((rate, channels, size)))
}

fn work(live: &Path, title: &str, log: &mut fs::File) -> Result<()> {
    let hidden = super::run::hidden();
    let mut speaker = if hidden { None } else { Speaker::load(title) };
    if speaker.is_none() { writeln!(log, "no sound: {}", if hidden { "hidden" } else { "libpulse-simple is missing" })?; }
    let mut pipe = fs::File::options().read(true).write(true).custom_flags(OFlags::NONBLOCK.bits() as i32).open(live.join("audio"))?;
    let _ = fcntl_setpipe_size(&pipe, 8192); // A short queue keeps the delay short.
    let requested = |name: &str| fs::remove_file(live.join(name)).is_ok();
    let (mut data, mut buffer) = (Vec::new(), vec![0; LONGEST]);
    let (mut dialog, mut device, mut level, mut checked): (Option<Child>, _, _, Option<Instant>) = (None, String::new(), QUIET, None);
    let mut total = 0u64;
    loop {
        if checked.is_none_or(|c| c.elapsed() > Duration::from_millis(100)) {
            checked = Some(Instant::now());
            device = setting("audio-device");
            level = setting("audio-volume").parse().map_or(QUIET, |v: u32| v.min(100));
            let new = match (requested("volume-up"), requested("volume-down")) { (true, false) => (level + 5).min(100), (false, true) => level.saturating_sub(5), _ => level };
            if new != level { level = new; save("audio-volume", &level.to_string())?; }
            if requested("pick-audio") && dialog.is_none() {
                match choose(title) { Ok(child) => dialog = Some(child), Err(error) => writeln!(log, "cannot list devices: {error}")? }
            }
            if let Some(Some(status)) = dialog.as_mut().map(|d| d.try_wait()).transpose()? {
                let mut name = String::new();
                if let Some(mut out) = dialog.take().and_then(|d| d.stdout) { out.read_to_string(&mut name)?; }
                let name = name.trim();
                if status.success() && !name.is_empty() { save("audio-device", if name == "default" { "" } else { name })?; }
            }
        }
        let wait = Timespec { tv_sec: 0, tv_nsec: 200_000_000 };
        if !poll(&mut [PollFd::new(&pipe, PollFlags::IN)], Some(&wait)).is_ok_and(|ready| ready > 0) { continue; }
        let n = match pipe.read(&mut buffer) { Ok(n) => n, Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue, Err(e) => return Err(e.into()) };
        data.extend_from_slice(&buffer[..n]);
        while let Some((rate, channels, size)) = block(&data)? {
            let samples = &mut data[12..12 + size];
            match &mut speaker {
                Some(speaker) => { scale(samples, level); speaker.play((rate, channels, device.clone()), samples, log); }
                None => {
                    if total == 0 { writeln!(log, "sound arrived: {rate} Hz, {channels} channels")?; }
                    total += size as u64;
                    std::thread::sleep(length(rate, channels, size));
                }
            }
            data.drain(..12 + size);
        }
    }
}

pub fn start(live: &Path, title: &str, mut log: fs::File) {
    let (live, title) = (live.to_path_buf(), title.to_string());
    std::thread::spawn(move || if let Err(error) = work(&live, &title, &mut log) { let _ = writeln!(log, "sound stopped: {error}"); });
}

#[cfg(test)]
mod tests;
