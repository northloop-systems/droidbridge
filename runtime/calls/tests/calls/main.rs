//! Both sides of the bridge with a real Java and a pretend app, on this computer.
use std::{env, ffi::{c_char, OsString}, fs::{self, File}, io, os::{fd::{AsRawFd, FromRawFd}, unix::process::CommandExt}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::OnceLock, thread, time::{Duration, Instant}};

extern "C" {
    fn memfd_create(name: *const c_char, flags: u32) -> i32;
    fn dup(from: i32) -> i32;
    fn dup2(from: i32, to: i32) -> i32;
}

fn java_home() -> PathBuf {
    if let Some(home) = env::var_os("JAVA_HOME") { return home.into(); }
    let shown = Command::new("java").args(["-XshowSettings:properties", "-version"]).output().expect("the tests need Java 21 or newer");
    let text = String::from_utf8_lossy(&shown.stderr).into_owned();
    text.lines().find_map(|line| line.trim().strip_prefix("java.home = ")).expect("Java does not say where it is").into()
}
fn run(command: &mut Command) {
    let done = command.output().unwrap();
    assert!(done.status.success(), "{command:?}\n{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
}
fn tool(name: &str) -> OsString { env::var_os(name.to_uppercase()).unwrap_or_else(|| name.into()) }
fn sources(folder: PathBuf) -> impl Iterator<Item = PathBuf> { fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()) }

fn java_sources(folder: &Path) -> Vec<PathBuf> {
    sources(folder.into()).flat_map(|path| if path.is_dir() { java_sources(&path) } else { vec![path] }).collect()
}

/// Java's side of the bridge, the pretend app's library, and the classes of both.
fn built() -> &'static Path {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("calls");
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        run(Command::new(tool("rustc")).args(["--edition=2021", "-D", "warnings", "-O", "-C", "panic=abort", "--crate-name", "ddb_calls", "--crate-type", "cdylib"])
            .args(env::var("RUSTFLAGS").unwrap_or_default().split_whitespace()).arg(here.join("src/host.rs")).arg("-o").arg(folder.join("libddb_calls.so")));
        let home = java_home();
        run(Command::new(tool("cc")).args(["-std=gnu17", "-O1", "-Wall", "-Werror", "-shared", "-fPIC", "-I"]).arg(home.join("include")).arg("-I").arg(home.join("include/linux")).arg(here.join("tests/app/app.c")).arg("-o").arg(folder.join("libapp.so")));
        let java = |to: &str, files: Vec<PathBuf>| run(Command::new(home.join("bin/javac")).args(["-nowarn", "-proc:none", "-d"]).arg(folder.join(to)).args(files));
        java("bridge", sources(here.join("tests/java/ddb/runtime")).chain(java_sources(&here.join("../android/src"))).collect());
        java("app", sources(here.join("tests/java/app")).collect());
        // As the launcher writes it, here for all methods. Some are not in the library, or not in the class.
        let shown = Command::new(home.join("bin/javap")).args(["-p", "-s", "-cp"]).arg(folder.join("app")).arg("app.Natives").output().unwrap();
        let shown = String::from_utf8(shown.stdout).unwrap();
        let mut lines = shown.lines();
        let mut methods = String::from("app/Missing\tnothing\t(I)I\n");
        while let Some(line) = lines.next() {
            if !line.contains(" native ") { continue; }
            let name = line.split('(').next().and_then(|start| start.rsplit(' ').next()).unwrap();
            let shape = lines.next().and_then(|line| line.trim().strip_prefix("descriptor: ")).unwrap();
            methods += &format!("app/Natives\t{name}\t{shape}\n");
        }
        assert!(methods.lines().count() > 30);
        fs::write(folder.join("methods"), methods).unwrap();
        folder
    })
}

/// Start a program with the shared memory.
fn start(command: &mut Command, memory: &File) -> Child {
    let memory = memory.as_raw_fd();
    // It may already have that number, and would then be closed without the copy.
    // SAFETY: This only makes two system calls between fork and exec.
    unsafe { command.pre_exec(move || if dup2(dup(memory), 5) == 5 { Ok(()) } else { Err(io::Error::last_os_error()) }) };
    command.spawn().unwrap()
}
/// Run a method of app.Checks. Returns what it wrote.
fn check(name: &str) -> String {
    let built = built();
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    // SAFETY: The name ends with a zero, and the new file has no other owner.
    let memory = unsafe { File::from_raw_fd(memfd_create(c"calls".as_ptr(), 1)) };
    memory.set_len((1 << 48) + (1 << 33)).unwrap();
    let log = || Stdio::from(File::options().append(true).create(true).open(folder.path().join("log")).unwrap());
    let mut app = start(Command::new(env!("CARGO_BIN_EXE_calls-guest")).stdin(Stdio::null()).stdout(log()).stderr(log()), &memory);
    let mut java = start(Command::new(java_home().join("bin/java")).args(["-Xcheck:jni", "--enable-native-access=ALL-UNNAMED", "-XX:-UsePerfData", "-Xmx128m", "-Xss256k", "-XX:+UseSerialGC", "-XX:TieredStopAtLevel=1", "-cp"]).arg(built.join("bridge"))
        .arg("ddb.runtime.CallsTest").args([built.join("libddb_calls.so"), built.join("app"), built.join("libapp.so"), built.join("methods"), name.into()]).current_dir(folder.path()).stdin(Stdio::null()).stdout(log()).stderr(log()), &memory);
    let until = Instant::now() + Duration::from_secs(60);
    let status = loop {
        if let Some(status) = java.try_wait().unwrap() { break Some(status); }
        if Instant::now() > until || app.try_wait().unwrap().is_some() { break None; }
        thread::sleep(Duration::from_millis(10));
    };
    let app_ended = app.try_wait().unwrap();
    for child in [&mut java, &mut app] { let _ = child.kill(); let _ = child.wait(); }
    let log = fs::read_to_string(folder.path().join("log")).unwrap();
    assert!(status.is_some_and(|status| status.success()), "Java: {status:?}, the app: {app_ended:?}\n{log}");
    log
}
/// Nothing else may be there: Java writes when something uses JNI in a wrong way. Only that the
/// pretend app does not look for exceptions after each call is fine.
fn good(name: &str) { writes(name, &["good"]); }
fn writes(name: &str, wanted: &[&str]) {
    let log = check(name);
    let rest: Vec<&str> = log.lines().filter(|line| !line.starts_with("\tat ") && !line.starts_with("\t- locked ") && !line.starts_with("WARNING in native method: JNI call made without checking exceptions")).collect();
    assert_eq!(rest, wanted, "{log}");
}

#[test] fn passes_every_kind_of_value() { good("values"); }
#[test] fn calls_methods_in_each_way() { good("methods"); }
#[test] fn reads_and_sets_fields() { good("fields"); }
#[test] fn calls_back_and_forth() { good("nested"); }
#[test] fn throws_and_catches() { good("exceptions"); }
#[test] fn uses_reflected_members() { good("reflection"); }
#[test] fn loads_libraries_for_the_app() { good("libraries"); }
#[test] fn copies_strings() { good("strings"); }
#[test] fn copies_arrays() { good("arrays"); }
#[test] fn shares_memory() { writes("memory", &["DDB the app asks for a buffer of Java that it cannot see", "good"]); }
#[test] fn has_a_partner_for_each_thread() { good("threads"); }
#[test] fn registers_and_keeps_references() { good("others"); }
#[test] fn is_fast_enough() { println!("{}", check("speed")); }
