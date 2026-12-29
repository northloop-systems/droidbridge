//! Runs a prepared app: one sandbox for its Java code, one for its ARM64 code,
//! one for the window, and the asset service that feeds them.
use super::{audio, prepare::{App, ASSET_BUDGET}, Result};
use std::{ffi::{CString, OsStr, OsString}, fs, io::{BufRead, BufReader, IsTerminal, Read, Write}, net::ToSocketAddrs, os::{fd::{AsRawFd, FromRawFd, OwnedFd}, unix::{ffi::OsStrExt, fs::{symlink, OpenOptionsExt, PermissionsExt}, process::CommandExt}},
    path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::atomic::{AtomicBool, Ordering}, time::{Duration, Instant}};

const SANDBOX: [&str; 15] = ["--unshare-user", "--unshare-pid", "--unshare-ipc", "--unshare-uts", "--new-session", "--die-with-parent", "--clearenv",
    "--setenv", "HOME", "/tmp", "--setenv", "LANG", "C.UTF-8", "--proc", "/proc"];
/// The system's own libraries. Arch looks for them only under /usr.
const LIBRARIES: [&str; 12] = ["--ro-bind", "/lib", "/lib", "--ro-bind", "/lib64", "/lib64", "--ro-bind", "/usr/lib", "/usr/lib", "--ro-bind-try", "/usr/lib64", "/usr/lib64"];

/// A command in an empty sandbox with only these folders, read-only.
pub fn offline(folders: &[(&Path, &str)]) -> Command {
    let mut command = Command::new("bwrap");
    command.args(SANDBOX).args(LIBRARIES).args(["--unshare-net", "--dev", "/dev", "--tmpfs", "/tmp"]);
    for (from, to) in folders { command.arg("--ro-bind").args([from.as_os_str(), to.as_ref()]); }
    command
}

/// What a step printed, or an error with the end of its complaint.
pub fn output(command: &mut Command) -> Result<Vec<u8>> {
    let done = command.stdin(Stdio::null()).output().map_err(|e| format!("{:?}: {e}", command.get_program()))?;
    if done.status.success() { return Ok(done.stdout); }
    let complaint = String::from_utf8_lossy(&done.stderr);
    let lines: Vec<_> = complaint.lines().collect();
    Err(format!("a preparation step failed ({}): {}", done.status, lines[lines.len().saturating_sub(12)..].join("\n")).into())
}

/// Limits and heap for the two uses of Java.
pub struct Java { limits: &'static [&'static str], heap: &'static str }
pub const CONVERT: Java = Java { limits: &["--as=2147483648", "--cpu=900", "--fsize=134217728"], heap: "-Xmx512m" };
const PLAY: Java = Java { limits: &["--as=1073741824"], heap: "-Xmx160m" };

pub fn jvm(jre: &Path, input: &Path, out: &Path, kind: Java) -> Command {
    let mut command = Command::new("prlimit");
    command.args(kind.limits).args(["--nofile=128", "--core=0", "bwrap"]).args(SANDBOX).args(LIBRARIES).arg("--unshare-net")
        .arg("--ro-bind").arg(jre).arg("/jdk").arg("--ro-bind").arg(input).arg("/input").arg("--bind").arg(out).arg("/out")
        .args(["--dev", "/dev", "--size", "16777216", "--tmpfs", "/tmp", "--chdir", "/out", "/jdk/bin/java", "-XX:ActiveProcessorCount=1", kind.heap,
            "-Xms32m", "-Xss256k", "-XX:+UseSerialGC", "-XX:-UsePerfData", "-XX:+DisableAttachMechanism", "-XX:CompressedClassSpaceSize=32m",
            "-XX:MaxMetaspaceSize=64m", "-XX:ReservedCodeCacheSize=24m", "-Djava.awt.headless=true", "-Djava.io.tmpdir=/tmp", "-Duser.timezone=UTC"]);
    command
}

/// The app's ARM64 side. It only gets the internet when `hosts` is given.
fn guest(runtime: &Path, app: &Path, live: &Path, save: &Path, hosts: Option<&Path>) -> Command {
    const APEX: &str = "/apex/com.android.runtime";
    let mut command = Command::new("prlimit");
    // Android's allocator and Unity reserve far more address space than they use.
    command.args(["--as=68719476736", "--data=4294967296", "--nofile=128", "--core=0", "bwrap"]).args(SANDBOX);
    let mut bind = |kind: &str, from: &Path, to: &str| { command.arg(kind).arg(from).arg(to); };
    if let Some(hosts) = hosts {
        bind("--ro-bind", hosts, "/system/etc/hosts");
        bind("--ro-bind", hosts, "/etc/hosts");
        // bwrap follows the link that this is on Arch.
        bind("--ro-bind", Path::new("/etc/ssl/certs/ca-certificates.crt"), "/system/etc/security/cacerts/ca-certificates.crt");
    }
    bind("--ro-bind", &runtime.join("bin/qemu-aarch64"), "/qemu-aarch64");
    for file in ["bin/linker64", "lib64/bionic/libc.so", "lib64/bionic/libdl.so", "lib64/bionic/libm.so"] {
        bind("--ro-bind", &runtime.join("bionic").join(file), &format!("{APEX}/{file}"));
    }
    bind("--ro-bind", &app.join("guest"), "/fixture");
    bind("--ro-bind", &app.join("guest/base.apk"), "/base.apk");
    bind("--ro-bind", live, "/ddb-live");
    bind("--bind", save, "/tmp");
    if hosts.is_none() { command.arg("--unshare-net"); }
    command.args(["--setenv", "ANDROID_ROOT", "/system", "--setenv", "ANDROID_DATA", "/data", "--setenv", "LD_LIBRARY_PATH"]).arg(format!("{APEX}/lib64/bionic:/fixture"))
        .args(["--symlink", &format!("{APEX}/bin/linker64"), "/system/bin/linker64", "--dir", "/data", "--dev", "/dev", "--chdir", "/fixture",
            "/qemu-aarch64", "-L", "/", "-s", "1048576", "/fixture/bionic_jni_harness"]);
    command
}

/// The bridge starts this for a picture of the app's first surface, as
/// `graphics-host EXECUTABLE FRAMES WIDTH HEIGHT`.
pub fn graphics_host() -> String {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 4 { return "bad graphics host request".into(); }
    unsafe { libc::alarm(15); } // Still counts after exec.
    let error = Command::new("prlimit").args(["--as=1610612736", "--data=536870912", "--cpu=10", "--nofile=128", "--core=0", "bwrap", "--unshare-net"]).args(SANDBOX).args(LIBRARIES)
        .args(["--setenv", "EGL_PLATFORM", "surfaceless", "--setenv", "LIBGL_ALWAYS_SOFTWARE", "true", "--setenv", "GALLIUM_DRIVER", "llvmpipe",
            "--setenv", "LP_NUM_THREADS", "1", "--setenv", "MESA_SHADER_CACHE_DISABLE", "true",
            "--ro-bind", "/usr/share/glvnd/egl_vendor.d", "/usr/share/glvnd/egl_vendor.d", "--ro-bind"])
        .arg(&args[0]).args(["/fixture/host-egl", "--dev", "/dev", "--size", "16777216", "--tmpfs", "/tmp", "--chdir", "/fixture", "/fixture/host-egl", "--installed-window"])
        .args(&args[1..]).exec();
    error.to_string()
}

/// The user's X cookie, for the window's sandbox.
fn cookie() -> Option<PathBuf> {
    std::env::var_os("XAUTHORITY").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".Xauthority"))).filter(|p| p.is_file())
}

fn window(runtime: &Path, live: &Path, title: &str, size: (u32, u32)) -> Command {
    // It sees the system read-only, without the user's files or the network.
    let mut command = Command::new("bwrap");
    command.args(["--unshare-net", "--unshare-pid", "--die-with-parent", "--ro-bind", "/", "/", "--dev-bind", "/dev", "/dev", "--proc", "/proc", "--tmpfs", "/home", "--tmpfs", "/mnt"]);
    command.arg("--dir").arg("/mnt/live").arg("--bind").arg(live).arg("/mnt/live").arg("--ro-bind").arg(runtime.join("bin/viewer")).arg("/mnt/viewer");
    if let Some(cookie) = cookie() { command.arg("--ro-bind").args([&cookie, Path::new("/mnt/cookie")]).args(["--setenv", "XAUTHORITY", "/mnt/cookie"]); }
    command.args(["--remount-ro", "/", "/mnt/viewer", "--live", "/mnt/live", title, &size.0.to_string(), &size.1.to_string()]);
    command
}

/// For tests: no window and no sound.
pub fn hidden() -> bool { std::env::var_os("DDB_HIDDEN").is_some() }

/// The app's C library has no resolver here, so look its servers up first.
fn hosts(names: &[String], path: &Path) -> Result<()> {
    let (found, answers) = std::sync::mpsc::channel();
    for server in names {
        let (server, found) = (server.clone(), found.clone());
        std::thread::spawn(move || {
            let lines: String = (server.as_str(), 443).to_socket_addrs().into_iter().flatten().filter(|a| a.is_ipv4()).map(|a| format!("{} {server}\n", a.ip())).collect();
            let _ = found.send(lines);
        });
    }
    let end = Instant::now() + Duration::from_secs(5);
    let mut text = String::new();
    for _ in names { if let Ok(lines) = answers.recv_timeout(end.saturating_duration_since(Instant::now())) { text += &lines; } }
    fs::write(path, text)?;
    Ok(())
}

/// Move the caller's sign-in to the app, now and whenever there is a new one, so
/// that it does not stay behind.
fn take(from: &Path, live: &Path) -> bool {
    let (new, to) = (live.join("google.new"), live.join("google"));
    let _ = fs::remove_file(&new);
    if !from.is_file() || fs::copy(from, &new).is_err() || fs::remove_file(from).is_err() { return false; }
    fs::set_permissions(&new, fs::Permissions::from_mode(0o600)).and_then(|()| fs::rename(&new, to)).is_ok()
}

/// Copy what the app's patch says to the standard output, for the program that
/// started this one. A terminal gets nothing, since the app is not trusted.
fn pass_on(from: &Path) -> Result<()> {
    if std::io::stdout().is_terminal() { return Ok(()); }
    // Open for both, so that it neither waits for the app nor ends with it.
    let mut from = fs::File::options().read(true).write(true).open(from)?;
    std::thread::spawn(move || {
        let (mut to, mut buffer) = (std::io::stdout(), [0; 1 << 14]);
        while let Ok(n @ 1..) = from.read(&mut buffer) { if to.write_all(&buffer[..n]).and_then(|()| to.flush()).is_err() { return; } }
    });
    Ok(())
}

struct Folder(PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
fn temporary() -> Result<Folder> {
    let mut template = std::env::temp_dir().join("droidbridge.XXXXXX").into_os_string().into_encoded_bytes();
    template.push(0);
    if unsafe { libc::mkdtemp(template.as_mut_ptr().cast()) }.is_null() { return Err(std::io::Error::last_os_error().into()); }
    template.pop();
    Ok(Folder(PathBuf::from(OsStr::from_bytes(&template))))
}

/// A process and everything it started, ended together.
struct Group(Child);
impl Group {
    fn start(command: &mut Command) -> Result<Self> {
        // SAFETY: both calls are safe between fork and exec.
        unsafe { command.pre_exec(|| { libc::setsid(); libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL); Ok(()) }); }
        Ok(Self(command.spawn().map_err(|e| format!("{:?}: {e}", command.get_program()))?))
    }
    fn wait(&mut self, seconds: u64) -> bool {
        let end = Instant::now() + Duration::from_secs(seconds);
        loop {
            if !matches!(self.0.try_wait(), Ok(None)) { return true; }
            if Instant::now() >= end { return false; }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
impl Drop for Group {
    fn drop(&mut self) {
        // The group can outlive its first process.
        unsafe { libc::kill(-(self.0.id() as i32), libc::SIGKILL); }
        let _ = self.0.wait();
    }
}

fn pipe() -> Result<(OwnedFd, OwnedFd)> {
    let mut ends = [0; 2];
    if unsafe { libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC) } != 0 { return Err(std::io::Error::last_os_error().into()); }
    // SAFETY: both were just opened and belong to nothing else.
    Ok(unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) })
}

/// Give the command these pipes as descriptors 3 to 6.
fn channels(command: &mut Command, ends: [&OwnedFd; 4]) {
    let ends = ends.map(|e| e.as_raw_fd());
    assert!(ends.iter().all(|e| *e > 6));
    // SAFETY: dup2 is safe between fork and exec.
    unsafe { command.pre_exec(move || {
        for (to, from) in (3..).zip(ends) { if libc::dup2(from, to) < 0 { return Err(std::io::Error::last_os_error()); } }
        Ok(())
    }); }
}

static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn stop(_: libc::c_int) { STOP.store(true, Ordering::Relaxed); }

/// The options of `droidbridge run`.
#[derive(Default)]
pub struct Options { pub size: (u32, u32), pub title: Option<String>, pub save: Option<PathBuf>, pub hosts: Vec<String>, pub activity: Option<String>, pub skip: Vec<String>,
    /// A library to load into the app, and patches for its files.
    pub patch: Option<PathBuf>, pub files: Vec<PathBuf>, pub options: Vec<String>, pub google: Option<PathBuf>, pub log: Option<PathBuf> }
pub enum End { Closed, Crashed }

pub fn play(runtime: &Path, folder: &Path, options: &Options) -> Result<End> {
    let app = App::read(folder)?;
    let title = options.title.as_deref().unwrap_or(&app.package);
    let save = options.save.clone().unwrap_or(folder.parent().ok_or("no folder")?.join("save"));
    super::private_dir(&save)?;
    // Keep the low descriptors taken, so that no pipe is in the way in `channels`.
    let mut low = Vec::new();
    loop {
        let file = fs::File::open("/dev/null")?;
        if file.as_raw_fd() >= 16 { break; }
        low.push(file);
    }
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] { unsafe { libc::signal(signal, stop as *const () as usize); } }
    let temporary = temporary()?;
    let dir = &temporary.0;
    let live = dir.join("live");
    for path in [&live, &dir.join("out")] { super::private_dir(path)?; }
    for name in ["gl", "input", "audio", "output", "clipboard", "clipboard-answer"] {
        let path = CString::new(live.join(name).into_os_string().into_encoded_bytes())?;
        if unsafe { libc::mkfifo(path.as_ptr(), 0o600) } != 0 { return Err(std::io::Error::last_os_error().into()); }
    }
    if let Some(patch) = &options.patch { fs::copy(patch, live.join("patch.so")).map_err(|e| format!("{}: {e}", patch.display()))?; }
    for name in &options.options { fs::write(live.join(format!("option-{name}")), "")?; }
    let log = |name: &str| fs::File::options().create(true).append(true).open(dir.join(name));

    let mut viewer = Group::start(window(runtime, &live, title, options.size).stdin(Stdio::null()).stdout(log("window.log")?).stderr(log("window.log")?))?;
    audio::start(&live, title, log("sound.log")?);
    if options.patch.is_some() { pass_on(&live.join("output"))?; }
    let mut servers = None;
    if !options.hosts.is_empty() {
        let path = dir.join("hosts");
        hosts(&options.hosts, &path)?;
        servers = Some(path);
    }
    if let Some(from) = &options.google {
        let end = Instant::now() + Duration::from_secs(30);
        while !take(from, &live) && Instant::now() < end && !STOP.load(Ordering::Relaxed) { std::thread::sleep(Duration::from_millis(20)); }
    }

    let (java_in, java_request) = pipe()?;
    let (java_response, java_out) = pipe()?;
    let (native_in, native_request) = pipe()?;
    let (native_response, native_out) = pipe()?;
    let java = runtime.join("java");
    let mut path = OsString::from(java.join("broker"));
    path.push(":");
    path.push(java.join("apksig.jar"));
    let mut service = Command::new(runtime.join("jre/bin/java"));
    service.args(["-XX:ActiveProcessorCount=1", "-Xmx128m", "-Djava.awt.headless=true", "-Xverify:all", "-cp"]).arg(path)
        .args(["SignedAssetService", "--pipes", ASSET_BUDGET]).arg(format!("--expected-signer={}", app.signer))
        .arg(runtime.join("bin/ddb-nested-apk-reader")).arg(folder.join("selected.apkm")).args([&app.package, "arm64-v8a"]).args(app.members())
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(log("app.log")?);
    channels(&mut service, [&java_in, &java_out, &native_in, &native_out]);
    let mut service = Group::start(&mut service)?;
    drop((java_in, java_out, native_in, native_out));
    let mut ready = String::new();
    BufReader::new(service.0.stdout.take().ok_or("no output")?).read_line(&mut ready)?;

    let status = if ready == "DDB signed asset service ready\n" {
        let host = dir.join("graphics-host");
        symlink(std::env::current_exe()?, &host)?;
        let mut java = jvm(&runtime.join("jre"), &folder.join("boot"), &dir.join("out"), PLAY);
        java.args(["-Xverify:all", "-Dddb.dataRoot=/out/data"]).arg(format!("-Dddb.display={}x{}", options.size.0, options.size.1));
        if let Some(activity) = &options.activity { java.arg(format!("-Dddb.activity={activity}")); }
        if !options.skip.is_empty() { java.arg(format!("-Dddb.skipLibraries={}", options.skip.join(","))); }
        java.args(["-Dddb.live=true", "-cp", "/input/compat.jar", "ddb.runtime.InstalledLauncher", &app.package, "--installed-general-surface", &app.entry]);
        let guest = guest(runtime, folder, &live, &save, servers.as_deref());
        let mut bridge = Command::new(runtime.join("runtime/supervisor"));
        bridge.args(["--asset-pipes", "--installed-general-combined-persistent"]).arg(java.get_program()).args(java.get_args())
            .arg("--").arg(guest.get_program()).args(guest.get_args())
            .arg("--installed-graphics").arg(host).arg(runtime.join("ndk/host-egl")).arg(dir.join("frame"))
            .arg("--installed-audio").arg(dir.join("sound.wav"))
            .env("DDB_LIVE", &live).current_dir(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(log("app.log")?);
        channels(&mut bridge, [&java_request, &java_response, &native_request, &native_response]);
        let mut bridge = Group::start(&mut bridge)?;
        drop((java_request, java_response, native_request, native_response));
        let status = loop {
            if let Some(status) = bridge.0.try_wait()? { break Some(status.success()); }
            if let Some(status) = viewer.0.try_wait()? {
                if !status.success() && !STOP.load(Ordering::Relaxed) {
                    keep_logs(dir, options);
                    return Err(format!("The app's window stopped: {}", last_line(&dir.join("window.log"))).into());
                }
                break None;
            }
            if STOP.load(Ordering::Relaxed) { break None; }
            if let Some(from) = &options.google { take(from, &live); }
            std::thread::sleep(Duration::from_millis(50));
        };
        // The app notices that its window is gone, and finishes writing.
        if status.is_none() { drop(viewer); bridge.wait(5); }
        // It may also have failed over that, before the loop saw the window end.
        status.filter(|_| !live.join("closed").exists())
    } else { Some(false) };
    drop(service.0.stdin.take());
    service.wait(3);
    keep_logs(dir, options);
    if status == Some(false) { explain(dir, options); return Ok(End::Crashed); }
    Ok(End::Closed)
}

/// Write the end of each log to the file that the caller wants.
fn keep_logs(dir: &Path, options: &Options) {
    let Some(to) = &options.log else { return };
    let text: Vec<u8> = [("window.log", 1 << 17), ("sound.log", 1 << 15), ("app.log", 1 << 20)].iter().flat_map(|(name, most)| {
        let text = fs::read(dir.join(name)).unwrap_or_default();
        text[text.len().saturating_sub(*most)..].to_vec()
    }).collect();
    // What an app says can be private.
    let kept = fs::File::options().create(true).write(true).truncate(true).mode(0o600).open(to).and_then(|mut file| file.write_all(&text));
    if let Err(error) = kept { eprintln!("{}: {error}", to.display()); }
}

/// Say why the app crashed.
fn explain(dir: &Path, options: &Options) {
    // The deepest cause that Java names is usually what DroidBridge lacks.
    let all = String::from_utf8_lossy(&fs::read(dir.join("app.log")).unwrap_or_default()).into_owned();
    let cause = all.lines().rev().find_map(|l| l.strip_prefix("Caused by: ").or_else(|| Some(l.strip_prefix("Exception in thread ")?.split_once("\" ")?.1)));
    eprintln!("The app stopped: {}", cause.unwrap_or("see the log"));
    if options.log.is_none() { eprintln!("Use --log FILE for the details."); }
}

fn last_line(path: &Path) -> String { fs::read_to_string(path).unwrap_or_default().lines().last().unwrap_or("no reason given").into() }
