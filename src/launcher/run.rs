//! Runs a prepared app: one sandbox for its Java code, one for its ARM64 code,
//! one for the window, and the asset service that feeds them.
use super::{audio, dialog::Dialogs, prepare::App, Result};
use command_fds::{CommandFdExt, FdMapping};
use rustix::{fs::{ftruncate, memfd_create, mknodat, FileType, MemfdFlags, Mode, CWD}, pipe::{pipe_with, PipeFlags}, process::{kill_process_group, Pid, Signal}};
use signal_hook::{consts::{SIGHUP, SIGINT, SIGTERM}, flag};
use std::{ffi::{OsStr, OsString}, fs, io::{BufRead, BufReader, IsTerminal, Read, Write}, net::ToSocketAddrs, os::{fd::OwnedFd, unix::{fs::{OpenOptionsExt, PermissionsExt}, process::CommandExt}},
    path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{atomic::{AtomicBool, Ordering}, Arc}, time::{Duration, Instant}};

const SANDBOX: [&str; 15] = ["--unshare-user", "--unshare-pid", "--unshare-ipc", "--unshare-uts", "--new-session", "--die-with-parent", "--clearenv",
    "--setenv", "HOME", "/tmp", "--setenv", "LANG", "C.UTF-8", "--proc", "/proc"];
/// Say which hardware and drivers the computer has. Android keeps them from apps too, and
/// without these mounts an app could read them.
const SECRETS: [&str; 3] = ["/proc/misc", "/proc/modules", "/proc/devices"];
fn sandbox(command: &mut Command) -> &mut Command {
    command.args(SANDBOX);
    // Opening it fails, as a sandbox like this one has no devices.
    for file in SECRETS.iter().filter(|file| Path::new(file).exists()) { command.args(["--ro-bind", "/dev/null", file]); }
    command
}
/// The system's own libraries. Arch looks for them only under /usr.
const LIBRARIES: [&str; 12] = ["--ro-bind", "/lib", "/lib", "--ro-bind", "/lib64", "/lib64", "--ro-bind", "/usr/lib", "/usr/lib", "--ro-bind-try", "/usr/lib64", "/usr/lib64"];

/// A command in an empty sandbox with only these folders, read-only.
pub fn offline(folders: &[(&Path, &str)]) -> Command {
    let mut command = Command::new("bwrap");
    sandbox(&mut command).args(LIBRARIES).args(["--unshare-net", "--dev", "/dev", "--tmpfs", "/tmp"]);
    for (from, to) in folders { command.arg("--ro-bind").args([from.as_os_str(), to.as_ref()]); }
    command
}

/// What a step printed, or an error with the end of its complaint.
pub fn output(command: &mut Command) -> Result<Vec<u8>> {
    let done = command.stdin(Stdio::null()).output().map_err(|e| format!("{:?}: {e}", command.get_program()))?;
    if done.status.success() { return Ok(done.stdout); }
    let complaint = String::from_utf8_lossy(&done.stderr);
    // Where in Java it happened would leave no room for what happened.
    let lines: Vec<_> = complaint.lines().filter(|line| !line.trim_start().starts_with("at ")).collect();
    Err(format!("a preparation step failed ({}): {}", done.status, lines[lines.len().saturating_sub(12)..].join("\n")).into())
}

/// Limits and heap for the two uses of Java.
pub struct Java { limits: &'static [&'static str], options: &'static [&'static str] }
pub const CONVERT: Java = Java { limits: &["--as=2147483648", "--cpu=900", "--fsize=134217728"], options: &["-Xmx512m", "-Xss256k", "-XX:ActiveProcessorCount=1", "-XX:CompressedClassSpaceSize=32m", "-XX:MaxMetaspaceSize=64m", "-XX:ReservedCodeCacheSize=24m"] };
const PLAY: Java = Java { limits: &["--as=1073741824"], options: &["-Xmx160m", "-Xss256k", "-XX:ActiveProcessorCount=1", "-XX:CompressedClassSpaceSize=32m", "-XX:MaxMetaspaceSize=64m", "-XX:ReservedCodeCacheSize=24m"] };
/// With the app's memory and more threads in it.
const CALLS: Java = Java { limits: &["--as=34359738368"], options: &["-Xmx512m", "-Xss1m", "-XX:ActiveProcessorCount=4", "-Dddb.calls=true"] };

/// With these folders too: how, from where and to where.
pub fn jvm(jre: &Path, input: &Path, out: &Path, kind: Java, more: &[(&str, &Path, &str)]) -> Command {
    let mut command = Command::new("prlimit");
    sandbox(command.args(kind.limits).args(["--nofile=128", "--core=0", "bwrap"])).args(LIBRARIES).arg("--unshare-net")
        .arg("--ro-bind").arg(jre).arg("/jdk").arg("--ro-bind").arg(input).arg("/input").arg("--bind").arg(out).arg("/out");
    for (how, from, to) in more { command.arg(how).arg(from).arg(to); }
    command.args(["--dev", "/dev", "--size", "16777216", "--tmpfs", "/tmp", "--chdir", "/out", "/jdk/bin/java", "-Xms32m", "-XX:+UseSerialGC", "-XX:-UsePerfData", "-XX:+DisableAttachMechanism", "-Djava.awt.headless=true", "-Djava.io.tmpdir=/tmp", "-Duser.timezone=UTC"]).args(kind.options);
    command
}

/// The fast cores, on a computer that also has slow ones. A game's main thread needs one, but
/// Linux often moves it to a slow one. None if there are few, or if the user has chosen cores.
pub fn fast_cores(root: &Path) -> Option<String> {
    let read = |file: &str| Some(fs::read_to_string(root.join(file)).ok()?.trim().to_owned());
    let count = |list: &str| list.split(',').map(|part| {
        let (first, last) = part.split_once('-').unwrap_or((part, part));
        Some((last.parse::<usize>().ok()?.checked_sub(first.parse().ok()?)?) + 1)
    }).sum::<Option<usize>>();
    let fast = read("sys/devices/cpu_core/cpus")?;
    let allowed = read("proc/self/status")?.lines().find_map(|line| Some(line.strip_prefix("Cpus_allowed_list:")?.trim().to_owned()))?;
    (count(&fast)? >= 4 && allowed == read("sys/devices/system/cpu/online")?).then_some(fast)
}
/// How many MiB of translated ARM64 code QEMU may keep. Once that is full, it throws all of
/// it away. Unity games need its usual 128 before they have even started.
const TRANSLATED: &str = "512";
/// The processor that apps see: one of a phone. QEMU's usual one can do everything, and spends
/// much time on protections, such as checking where jumps end, that few apps use.
const CPU: &str = "cortex-a76";
/// The app's ARM64 side. It only gets the internet when `hosts` is given.
fn guest(runtime: &Path, app: &Path, live: &Path, save: &Path, hosts: Option<&Path>, program: &str) -> Command {
    const APEX: &str = "/apex/com.android.runtime";
    let mut command = Command::new("prlimit");
    if let Some(cores) = fast_cores(Path::new("/")) {
        command = Command::new("taskset");
        command.args(["--cpu-list", &cores, "prlimit"]);
    }
    // Android's allocator and Unity reserve far more address space than they use.
    sandbox(command.args(["--as=68719476736", "--data=4294967296", "--nofile=128", "--core=0", "bwrap"]));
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
    if program == "calls_guest" { bind("--bind", save, "/data/user"); } else { bind("--bind", save, "/tmp"); }
    if hosts.is_none() { command.arg("--unshare-net"); }
    command.args(["--setenv", "ANDROID_ROOT", "/system", "--setenv", "ANDROID_DATA", "/data", "--setenv", "LD_LIBRARY_PATH"]).arg(format!("{APEX}/lib64/bionic:/fixture"))
        .args(["--symlink", &format!("{APEX}/bin/linker64"), "/system/bin/linker64", "--dir", "/data", "--dir", "/tmp", "--dev", "/dev", "--chdir", "/fixture",
            "/qemu-aarch64", "-L", "/", "-s", "1048576", "-tb-size", TRANSLATED, "-cpu", CPU]);
    command.arg(Path::new("/fixture").join(program));
    command
}

/// The user's X cookie, for the window's sandbox.
fn cookie() -> Option<PathBuf> {
    std::env::var_os("XAUTHORITY").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".Xauthority"))).filter(|p| p.is_file())
}

fn window(runtime: &Path, live: &Path, title: &str, size: (u32, u32)) -> Command {
    // It sees the system read-only, without the user's files or the network.
    let mut command = Command::new("bwrap");
    command.args(["--unshare-net", "--unshare-pid", "--new-session", "--die-with-parent", "--ro-bind", "/", "/", "--dev-bind", "/dev", "/dev", "--proc", "/proc", "--tmpfs", "/home", "--tmpfs", "/mnt"]);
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

/// A command that ends with this program, whatever ends that. The sandboxes do
/// this by themselves.
pub fn tied(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new("setpriv");
    command.args(["--pdeathsig", "KILL"]).arg(program);
    command
}

/// A process and everything it started, ended together.
struct Group(Child);
impl Group {
    /// Takes the command, and with that closes its ends of the pipes here.
    fn start(mut command: Command) -> Result<Self> {
        Ok(Self(command.process_group(0).spawn().map_err(|e| format!("{:?}: {e}", command.get_program()))?))
    }
    fn wait(&mut self, seconds: u64) -> bool {
        let end = Instant::now() + Duration::from_secs(seconds);
        loop {
            if !matches!(self.0.try_wait(), Ok(None)) { return true; }
            if Instant::now() >= end { return false; }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    /// It ended by a signal, which its sandbox passes on as a number from 128 on.
    fn crashed(&mut self) -> bool {
        matches!(self.0.try_wait(), Ok(Some(status)) if status.code().is_none_or(|code| code >= 128))
    }
}
impl Drop for Group {
    fn drop(&mut self) {
        // The group can outlive its first process.
        let _ = kill_process_group(Pid::from_child(&self.0), Signal::KILL);
        let _ = self.0.wait();
    }
}

/// Give the command these as descriptors from 3 on.
fn channels<const N: usize>(command: &mut Command, ends: [OwnedFd; N]) -> Result<()> {
    command.fd_mappings((3..).zip(ends).map(|(child_fd, parent_fd)| FdMapping { parent_fd, child_fd }).collect())?;
    Ok(())
}

/// Start both sides, which meet in a file in memory. It is as large as all addresses that the app
/// can have, but only what is used takes memory.
fn meet(mut java: Command, mut app: Command, dir: &Path, [java_request, java_response, app_request, app_response]: [OwnedFd; 4]) -> Result<[Group; 2]> {
    const SIZE: u64 = (1 << 48) + (1 << 33);
    let memory = memfd_create("droidbridge", MemfdFlags::CLOEXEC)?;
    ftruncate(&memory, SIZE)?;
    let log = || fs::File::options().create(true).append(true).open(dir.join("app.log"));
    for command in [&mut java, &mut app] { command.current_dir(dir).stdin(Stdio::null()).stdout(log()?).stderr(log()?); }
    channels(&mut java, [java_request, java_response, memory.try_clone()?])?;
    channels(&mut app, [app_request, app_response, memory])?;
    Ok([Group::start(java)?, Group::start(app)?])
}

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
    // The bridge starts the app in another folder.
    let save = fs::canonicalize(save)?;
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [SIGINT, SIGTERM, SIGHUP] { flag::register(signal, stop.clone())?; }
    let stopped = || stop.load(Ordering::Relaxed);
    let temporary = tempfile::Builder::new().prefix("droidbridge.").tempdir()?;
    let dir = temporary.path();
    let live = dir.join("live");
    let answers = dir.join("answers");
    for path in [&live, &dir.join("out"), &answers] { super::private_dir(path)?; }
    for name in ["gl", "gl-answer", "input", "audio", "output", "clipboard", "clipboard-answer"] {
        mknodat(CWD, live.join(name), FileType::Fifo, Mode::RUSR | Mode::WUSR, 0)?;
    }
    if let Some(patch) = &options.patch { fs::copy(patch, live.join("patch.so")).map_err(|e| format!("{}: {e}", patch.display()))?; }
    for name in &options.options { fs::write(live.join(format!("option-{name}")), "")?; }
    let log = |name: &str| fs::File::options().create(true).append(true).open(dir.join(name));

    let mut viewer = window(runtime, &live, title, options.size);
    viewer.stdin(Stdio::null()).stdout(log("window.log")?).stderr(log("window.log")?);
    let mut viewer = Group::start(viewer)?;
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
        while !take(from, &live) && Instant::now() < end && !stopped() { std::thread::sleep(Duration::from_millis(20)); }
    }

    let pipe = || pipe_with(PipeFlags::CLOEXEC);
    let (java_in, java_request) = pipe()?;
    let (java_response, java_out) = pipe()?;
    let (native_in, native_request) = pipe()?;
    let (native_response, native_out) = pipe()?;
    let java = runtime.join("java");
    let mut path = OsString::from(java.join("broker"));
    path.push(":");
    path.push(java.join("apksig.jar"));
    let mut service = tied(runtime.join("jre/bin/java"));
    service.args(["-XX:ActiveProcessorCount=1", "-Xmx128m", "-Djava.awt.headless=true", "-Xverify:all", "-cp"]).arg(path)
        .arg("SignedAssetService")
        .arg(runtime.join("bin/ddb-nested-apk-reader")).arg(folder.join("selected.apkm")).args([&app.package, &app.signer]).args(app.members())
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(log("app.log")?);
    channels(&mut service, [java_in, java_out, native_in, native_out])?;
    let mut service = Group::start(service)?;
    let mut ready = String::new();
    BufReader::new(service.0.stdout.take().ok_or("no output")?).read_line(&mut ready)?;

    let status = if ready == "DDB signed asset service ready\n" {
        // Which of the two bridges connects the app's Java and ARM64 sides
        let calls = std::env::var_os("DDB_CALLS").is_some();
        // What the app sees in the same place from both sides
        let guest_files = folder.join("guest");
        let shared = [("--bind", save.as_path(), "/data/user"), ("--ro-bind", &guest_files, "/fixture"), ("--ro-bind", &answers, "/answers"), ("--ro-bind", &live, "/ddb-live")];
        let mut java = jvm(&runtime.join("jre"), &folder.join("boot"), &dir.join("out"), if calls { CALLS } else { PLAY }, if calls { &shared } else { &[] });
        java.args(["-Xverify:all", if calls { "-Dddb.dataRoot=/data/user/0" } else { "-Dddb.dataRoot=/out/data" }]).arg(format!("-Dddb.display={}x{}", options.size.0, options.size.1));
        if std::env::var_os("DDB_LOG").is_some() { java.arg("-Dddb.log=true"); }
        if let Some(activity) = &options.activity { java.arg(format!("-Dddb.activity={activity}")); }
        if !options.skip.is_empty() { java.arg(format!("-Dddb.skipLibraries={}", options.skip.join(","))); }
        java.args(["-cp", "/input/compat.jar", "ddb.runtime.InstalledLauncher", &app.package, &app.entry]);
        let guest = guest(runtime, folder, &live, &save, servers.as_deref(), if calls { "calls_guest" } else { "bionic_jni_harness" });
        let ends = [java_request, java_response, native_request, native_response];
        let mut bridge: Vec<Group> = if calls { meet(java, guest, dir, ends)?.into() } else {
            let mut bridge = tied(runtime.join("runtime/supervisor"));
            bridge.arg(java.get_program()).args(java.get_args())
                .arg("--").arg(guest.get_program()).args(guest.get_args())
                .current_dir(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(log("app.log")?);
            channels(&mut bridge, ends)?;
            vec![Group::start(bridge)?]
        };
        let mut dialogs = Dialogs::new(&dir.join("out"), &answers, title);
        let status = loop {
            // Neither side is of use without the other. The first is the one that knows how it went.
            let mut ended = None;
            for side in &mut bridge { if let (None, Some(status)) = (ended, side.0.try_wait()?) { ended = Some(status.success()); } }
            if ended.is_some() { break ended; }
            if let Some(status) = viewer.0.try_wait()? {
                if !status.success() && !stopped() {
                    keep_logs(dir, options);
                    return Err(format!("The app's window stopped: {}", last_line(&dir.join("window.log"))).into());
                }
                break None;
            }
            if stopped() { break None; }
            if let Some(from) = &options.google { take(from, &live); }
            if calls { if let Err(error) = dialogs.tend() { writeln!(log("app.log")?, "cannot show a dialog: {error}")?; } }
            std::thread::sleep(Duration::from_millis(50));
        };
        // The app notices that its window is gone, and finishes writing.
        if status.is_none() { drop(viewer); bridge[0].wait(5); }
        // An app that ends by itself takes its window along, which may still have to
        // hand over what was copied.
        else if viewer.wait(2) && status == Some(true) && viewer.crashed() {
            keep_logs(dir, options);
            return Err("The app's window crashed".into());
        }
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
