//! Starts Java with the bridge and a small app, whose sources are in tests/java.
use std::{env, fs, io::{BufRead, BufReader, Write}, os::unix::process::ExitStatusExt, path::{Path, PathBuf}, process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio}, sync::{atomic::{AtomicUsize, Ordering}, OnceLock}, thread, time::{Duration, Instant}};

/// The app's methods by number, without their names, as NativeBootstrap finds them.
pub const SHAPES: [&str; 46] = ["()V", "()I", "()J", "()Z", "(I)V", "(I)I", "(I)J", "(I)Z", "(J)V", "(J)I", "(J)J", "(J)Z", "(Z)V", "(Z)I", "(Z)J", "(Z)Z",
    "(Ljava/lang/String;)V", "(ILjava/lang/String;J)V", "(II)V", "(JJ)V", "(JJZ)V", "(Ljava/lang/Object;)V", "(Landroid/view/Surface;)I",
    "([B)V", "([I)V", "()[B", "()[I", "([B)[B", "([I)[I", "(Landroid/content/res/AssetManager;)I", "()Ljava/lang/String;", "(Ljava/lang/String;)Ljava/lang/String;",
    "(JJJLjava/lang/String;)V", "(JJLjava/lang/String;)V", "(ILjava/lang/String;Ljava/lang/String;J)V", "(Landroid/content/Context;)V", "(Landroid/view/Surface;)V",
    "(ILandroid/view/Surface;)V", "(ILandroid/view/Surface;)Z", "(Ljava/lang/String;)Z", "(IIII)V", "(JJJJ)V",
    "(JLjava/lang/Class;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;", "(Landroid/content/res/AssetManager;)V", "(Lgame/Token;)V", "(Lgame/Other;)Z"];
pub fn declarations() -> String {
    let mut text: String = SHAPES.iter().enumerate().map(|(i, shape)| format!("game/Natives\ta{i:02}\t{shape}\t{}\n", if i % 2 == 0 { 'S' } else { 'I' })).collect();
    text += "game/Other\town\t()V\tI\n";
    text
}

fn java(name: &str) -> PathBuf {
    env::var_os("JAVA_HOME").map(|home| Path::new(&home).join("bin").join(name)).filter(|path| path.exists()).unwrap_or_else(|| name.into())
}
fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() { sources(&path, found); } else if path.extension().is_some_and(|e| e == "java") { found.push(path); }
    }
}
/// The folder with the compiled classes: `api` and `app`.
fn classes() -> &'static Path {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("bridge-classes");
        let _ = fs::remove_dir_all(&folder);
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let compile = |from: &[&str], to: &str| {
            let mut files = Vec::new();
            for path in from { sources(&here.join(path), &mut files); }
            let done = Command::new(java("javac")).args(["-nowarn", "-proc:none", "-cp"]).arg(folder.join("api")).arg("-d").arg(folder.join(to)).args(files).output().expect("the tests need Java 21 or newer");
            assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        };
        compile(&["../../android/api", "../../android-threading/src", "../../android-package-assets/src", "tests/java/ddb"], "api");
        compile(&["tests/java/game"], "app");
        folder
    })
}
/// The bridge, built as runtime/bridge/build.sh does it.
fn library() -> &'static Path {
    static LIBRARY: OnceLock<PathBuf> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("bridge-library");
        fs::create_dir_all(&folder).unwrap();
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src");
        let (common, library) = (folder.join("libddb_host_jni.rlib"), folder.join("libddb_live_jni.so"));
        let build = |name: &str, kind: &str, file: &str, to: &Path, more: &[String]| {
            let done = Command::new(env::var_os("RUSTC").unwrap_or_else(|| "rustc".into())).args(["--edition=2021", "-D", "warnings", "-C", "panic=abort", "--crate-name", name, "--crate-type", kind])
                .args(env::var("RUSTFLAGS").unwrap_or_default().split_whitespace()).args(more).arg(source.join(file)).arg("-o").arg(to).output().unwrap();
            assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        };
        build("ddb_fixture_jni", "rlib", "abi.rs", &common, &[]);
        build("ddb_live_jni", "cdylib", "host.rs", &library, &["--extern".into(), format!("ddb_fixture_jni={}", common.display())]);
        library
    })
}

/// Checks cases at the same time, as each needs a Java of its own.
pub fn each<T: Sync>(cases: &[T], check: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    thread::scope(|scope| for _ in 0..4 {
        scope.spawn(|| while let Some(case) = cases.get(next.fetch_add(1, Ordering::Relaxed)) { check(case); });
    });
}

pub struct Session { pub folder: tempfile::TempDir, child: Child, input: Option<ChildStdin>, output: BufReader<ChildStdout> }
impl Session {
    pub fn new(declarations: &str, calls: &[&str]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let classes = classes();
        fs::write(folder.path().join("declarations"), declarations).unwrap();
        // Java checks how the bridge uses it. The limit of one byte keeps the system from writing down
        // the memory of each Java that the bridge ends, which takes seconds.
        let mut child = Command::new("prlimit").arg("--core=1").arg(java("java")).args(["-Xcheck:jni", "-Xmx128m", "-Xss256k", "-XX:+UseSerialGC", "-XX:TieredStopAtLevel=1", "-cp"]).arg(classes.join("api")).arg("ddb.runtime.BridgeDriver")
            .arg(library()).arg(classes.join("app")).arg("declarations").args(calls.iter().map(|call| call.replace("FOLDER", folder.path().to_str().unwrap())))
            .current_dir(folder.path()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(fs::File::create(folder.path().join("errors")).unwrap()).spawn().expect("the tests need Java 21 or newer");
        let (input, output) = (child.stdin.take(), BufReader::new(child.stdout.take().unwrap()));
        Self { folder, child, input, output }
    }
    /// An app whose methods are bound.
    pub fn start(calls: &[&str]) -> Self {
        let mut session = Self::new(&declarations(), calls);
        session.plan();
        session.write("REGISTER_GENERAL\n");
        session.expect("GENERAL_BOUND");
        session.write("GENERAL_ACK\n");
        session
    }
    pub fn plan(&mut self) {
        for line in ["JVM_GENERAL", "3 47", "game/Natives", "game/Other", "game/Token"] { self.expect(line); }
        for (i, shape) in SHAPES.iter().enumerate() { self.expect(&format!("0 {} a{i:02} {shape}", if i % 2 == 0 { 'S' } else { 'I' })); }
        self.expect("1 I own ()V");
    }
    pub fn write(&mut self, text: &str) { let _ = self.input.as_mut().unwrap().write_all(text.as_bytes()); }
    pub fn hang_up(&mut self) { self.input = None; }
    pub fn line(&mut self) -> String { let mut line = String::new(); self.output.read_line(&mut line).unwrap(); line.trim_end().into() }
    pub fn expect(&mut self, text: &str) { 
        let line = self.line();
        // Without a line Java has ended, and says why.
        if line.is_empty() && !text.is_empty() { let _ = self.child.wait(); }
        assert_eq!(line, text, "Java says:\n{}", self.errors());
    }
    pub fn errors(&self) -> String { fs::read_to_string(self.folder.path().join("errors")).unwrap() }
    /// Waits until the app has said this.
    pub fn sees(&mut self, text: &str) {
        let until = Instant::now() + Duration::from_secs(20);
        while !self.errors().contains(text) {
            assert!(Instant::now() < until, "no {text:?}:\n{}", self.errors());
            thread::sleep(Duration::from_millis(5));
        }
    }
    fn wait(&mut self) -> ExitStatus {
        self.hang_up();
        assert_eq!(self.line(), "", "nothing more is said");
        let status = self.child.wait().unwrap();
        let errors = self.errors();
        assert!(!errors.contains("WARNING in native method") && !errors.contains("FATAL ERROR in native method"), "{errors}");
        status
    }
    /// Everything went well, and the app saw this.
    pub fn end(mut self, seen: &[&str]) {
        let status = self.wait();
        let errors = self.errors();
        assert!(status.success(), "{errors}");
        let lines: Vec<_> = errors.lines().filter(|line| !line.is_empty() && !line.starts_with("WARNING: ")).collect();
        assert_eq!(lines, [&["bound"], seen].concat());
    }
    /// The bridge ended the app, having said this.
    pub fn aborts(mut self, complaint: &str) {
        let status = self.wait();
        let errors = self.errors();
        assert!(status.signal() == Some(6) && errors.contains(complaint) && errors.contains("DDB native call refused"), "{status}, {complaint:?}:\n{errors}");
    }
    /// Java got an exception with this text.
    pub fn throws(mut self, complaint: &str) {
        let status = self.wait();
        let errors = self.errors();
        assert!(status.code() == Some(1) && errors.contains(complaint), "{status}, {complaint:?}:\n{errors}");
    }
}
impl Drop for Session { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }
