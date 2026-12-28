//! Plays the app's sound. The app is not trusted: it sends only a format and
//! samples, both checked here. A block is three little-endian 32-bit numbers
//! (rate, channels, bytes) and 16-bit samples. Files that appear in the live
//! folder are requests from the window.
use super::Result;
use std::{ffi::{c_char, c_int, c_void, CString}, fs, io::{Read, Write}, os::{fd::AsRawFd, unix::fs::OpenOptionsExt}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, ptr, time::{Duration, Instant}};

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

#[repr(C)]
struct Format { format: c_int, rate: u32, channels: u8 }
#[repr(C)]
struct Buffering { maximum: u32, target: u32, prebuffer: u32, request: u32, fragment: u32 }
type New = unsafe extern "C" fn(*const c_char, *const c_char, c_int, *const c_char, *const c_char, *const Format, *const c_void, *const Buffering, *mut c_int) -> *mut c_void;
type Play = unsafe extern "C" fn(*mut c_void, *const c_void, usize, *mut c_int) -> c_int;
type Free = unsafe extern "C" fn(*mut c_void);

/// A PulseAudio or PipeWire stream.
struct Speaker { title: CString, new: New, play: Play, free: Free, stream: *mut c_void, key: (u32, u32, String), retry: Instant }

impl Speaker {
    fn load(title: &str) -> Option<Self> {
        // SAFETY: the types are those of pulse/simple.h.
        unsafe {
            let library = libc::dlopen(c"libpulse-simple.so.0".as_ptr(), libc::RTLD_NOW);
            if library.is_null() { return None; }
            let [new, play, free] = [c"pa_simple_new", c"pa_simple_write", c"pa_simple_free"].map(|n| libc::dlsym(library, n.as_ptr()));
            if new.is_null() || play.is_null() || free.is_null() { return None; }
            Some(Self { title: CString::new(title).unwrap_or_default(), new: std::mem::transmute::<*mut c_void, New>(new), play: std::mem::transmute::<*mut c_void, Play>(play), free: std::mem::transmute::<*mut c_void, Free>(free),
                stream: ptr::null_mut(), key: Default::default(), retry: Instant::now() })
        }
    }

    fn close(&mut self) {
        if !self.stream.is_null() { unsafe { (self.free)(self.stream) } }
        self.stream = ptr::null_mut();
    }

    fn open(&mut self, log: &mut fs::File) {
        let (rate, channels, device) = &self.key;
        let format = Format { format: 3, rate: *rate, channels: *channels as u8 };
        const KEEP: u32 = u32::MAX;
        let buffering = Buffering { maximum: KEEP, target: rate / 20 * channels * 2, prebuffer: KEEP, request: KEEP, fragment: KEEP };
        for name in [device.as_str(), ""] {
            let Ok(target) = CString::new(name) else { continue };
            let target = if name.is_empty() { ptr::null() } else { target.as_ptr() };
            let mut error = 0;
            self.stream = unsafe { (self.new)(ptr::null(), self.title.as_ptr(), 1, target, c"Game".as_ptr(), &format, ptr::null(), &buffering, &mut error) };
            let name = if name.is_empty() { "the default device" } else { name };
            if !self.stream.is_null() { let _ = writeln!(log, "playing {rate} Hz, {channels} channels on {name}"); return; }
            let _ = writeln!(log, "cannot open {name}: error {error}");
        }
        self.retry = Instant::now() + Duration::from_secs(2);
    }

    fn play(&mut self, key: (u32, u32, String), data: &[u8], log: &mut fs::File) {
        if self.key != key { self.close(); self.key = key; self.retry = Instant::now(); }
        if self.stream.is_null() && Instant::now() >= self.retry { self.open(log); }
        if self.stream.is_null() { std::thread::sleep(length(self.key.0, self.key.1, data.len())); }
        else if unsafe { (self.play)(self.stream, data.as_ptr().cast(), data.len(), ptr::null_mut()) } < 0 {
            let _ = writeln!(log, "the audio server ended the stream");
            self.close();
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
    let mut pipe = fs::File::options().read(true).write(true).custom_flags(libc::O_NONBLOCK).open(live.join("audio"))?;
    unsafe { libc::fcntl(pipe.as_raw_fd(), libc::F_SETPIPE_SZ, 8192); } // A short queue keeps the delay short.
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
        let mut wait = libc::pollfd { fd: pipe.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        if unsafe { libc::poll(&mut wait, 1, 200) } <= 0 { continue; }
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
mod tests {
    use super::*;

    #[test]
    fn blocks_are_checked() {
        let make = |rate: u32, channels: u32, size: u32, have: usize| { let mut v: Vec<u8> = [rate, channels, size].iter().flat_map(|n| n.to_le_bytes()).collect(); v.resize(12 + have, 0); v };
        assert_eq!(block(&make(24000, 2, 8, 8)).unwrap(), Some((24000, 2, 8)));
        assert_eq!(block(&make(24000, 2, 8, 7)).unwrap(), None);
        for (rate, channels, size) in [(0, 2, 8), (24000, 0, 8), (24000, 9, 18), (24000, 2, 6), (24000, 2, 0), (24000, 1, 1 << 17)] { assert!(block(&make(rate, channels, size, 0)).is_err()); }
    }

    #[test]
    fn volume_is_squared() {
        let mut data = 1000i16.to_le_bytes().to_vec();
        data.extend((-1000i16).to_le_bytes());
        scale(&mut data, 50);
        assert_eq!(data, [250i16.to_le_bytes(), (-250i16).to_le_bytes()].concat());
    }
}
