//! Runs the game's side of the bridge with the pretend game from tests/game, in
//! a sandbox with the same folders as the real one, and speaks for the Java side.
use std::{fs, io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio}, thread::sleep, time::{Duration, Instant}};

/// Everything the app's side can use, before it starts.
pub struct Setup { folder: tempfile::TempDir, extra: Vec<String> }
impl Setup {
    pub fn new() -> Self {
        let setup = Self { folder: tempfile::tempdir().unwrap(), extra: Vec::new() };
        for name in ["fixture", "live", "save"] { fs::create_dir(setup.at(name)).unwrap(); }
        fs::copy(env!("PRETEND_GAME"), setup.at("fixture/libddb_admitted_module.so")).unwrap();
        for name in ["libandroid.so", "libOpenSLES.so", "libEGL.so"] { fs::hard_link(setup.at("fixture/libddb_admitted_module.so"), setup.at("fixture").join(name)).unwrap(); }
        setup.file("fixture/app", "org.example.app\nsplit_one.apk\nsplit_two.apk\n").file("live/gl", "")
    }
    pub fn at(&self, name: &str) -> PathBuf { self.folder.path().join(name) }
    pub fn file(self, name: &str, text: &str) -> Self { fs::write(self.at(name), text).unwrap(); self }
    pub fn pipe(self, name: &str) -> Self {
        assert!(Command::new("mkfifo").arg(self.at(name)).status().unwrap().success());
        self
    }
    pub fn patched(self) -> Self {
        fs::hard_link(self.at("fixture/libddb_admitted_module.so"), self.at("live/patch.so")).unwrap();
        self
    }
    pub fn certificates(mut self, text: &str) -> Self {
        self = self.file("certificates", text);
        let from = self.at("certificates").to_str().unwrap().into();
        self.extra.extend(["--ro-bind".into(), from, "/system/etc/security/cacerts/ca-certificates.crt".into()]);
        self
    }

    /// Only starts the program and says these lines.
    pub fn raw(self, lines: &str) -> Session {
        let program = env!("CARGO_BIN_EXE_guest");
        let mut command = Command::new("sh");
        // The bridge gives file 7 to the graphics.
        command.args(["-c", "out=$1; shift; exec \"$@\" 7>\"$out\"", "sh"]).arg(self.at("frames"));
        command.args(["bwrap", "--unshare-all", "--die-with-parent", "--proc", "/proc", "--dev", "/dev"]);
        for folder in ["/usr", "/lib", "/lib64"] {
            match fs::read_link(folder) {
                Ok(to) => { command.arg("--symlink").arg(to).arg(folder); }
                Err(_) => { command.args(["--ro-bind", folder, folder]); }
            }
        }
        command.arg("--ro-bind").arg(self.at("fixture")).arg("/fixture").arg("--ro-bind").arg(self.at("live")).arg("/ddb-live").arg("--bind").arg(self.at("save")).arg("/tmp")
            .args(["--ro-bind", program, "/guest"]).args(&self.extra);
        // Where the coverage goes, if it is measured.
        if let Some(folder) = std::env::var_os("LLVM_PROFILE_FILE").as_deref().and_then(|f| Path::new(f).parent()) { command.arg("--bind").args([folder, folder]); }
        let mut child = command.arg("/guest").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(fs::File::create(self.at("errors")).unwrap()).spawn().unwrap();
        let (input, output) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
        let mut session = Session { setup: self, child, input: Some(input), output, read: 0, window: 0 };
        session.write(lines);
        session
    }
    /// A running game, whose frames have begun.
    pub fn start(self) -> Session {
        let mut session = self.raw("11\n2 4\norg/example/Game\ncom/unity3d/player/UnityPlayer\n\
            0 S check (Ljava/lang/String;)V\n1 I nativeRender ()Z\n1 I initJni (Landroid/content/Context;)V\n1 I nativeRecreateGfxState (ILandroid/view/Surface;)V\n");
        session.expect("GENERAL_READY");
        session.write("START\n");
        session.say("register");
        session.call("C 2 0 0 0 7 32 0 0 0\n", 0);
        session.say("start");
        assert_eq!(session.seen(), ["initJni", "message"]);
        session
    }
}

pub struct Session { setup: Setup, child: Child, input: Option<ChildStdin>, output: BufReader<ChildStdout>, read: usize, window: u32 }
impl Session {
    pub fn at(&self, name: &str) -> PathBuf { self.setup.at(name) }
    pub fn errors(&self) -> String { String::from_utf8_lossy(&fs::read(self.at("errors")).unwrap()).into_owned() }
    /// The end of that.
    fn last_errors(&self) -> String { let all = self.errors(); let lines: Vec<_> = all.lines().collect(); lines[lines.len().saturating_sub(15)..].join("\n") }
    pub fn write(&mut self, text: &str) { let _ = self.input.as_mut().unwrap().write_all(text.as_bytes()); }
    fn line(&mut self) -> String { let mut line = String::new(); self.output.read_line(&mut line).unwrap(); line }
    pub fn expect(&mut self, text: &str) {
        let line = self.line();
        assert_eq!(line.trim_end(), text, "the bridge says:\n{}", self.last_errors());
    }
    /// Call one of the game's methods.
    pub fn call(&mut self, request: &str, result: i64) { self.write(request); self.expect(&format!("GENERAL_RESULT {result}")); }
    /// The line and the text that pass a string to method 0.
    pub fn request(text: &str) -> String {
        let units: Vec<u16> = text.encode_utf16().collect();
        let hex: String = units.iter().map(|u| format!("{u:04x}")).collect();
        // Java writes both halves of a pair by themselves.
        let bytes: Vec<u8> = units.iter().flat_map(|&u| match u { 1..0x80 => vec![u as u8], 0 | 0x80..0x800 => vec![0xc0 | (u >> 6) as u8, 0x80 | (u & 63) as u8], _ => vec![0xe0 | (u >> 12) as u8, 0x80 | (u >> 6 & 63) as u8, 0x80 | (u & 63) as u8] }).collect();
        format!("C 0 0 0 0 2 32 0 {} {}\n{hex}\n{}\n", units.len(), bytes.len(), bytes.iter().map(|b| format!("{b:02x}")).collect::<String>())
    }
    /// A command for the game, now.
    pub fn say(&mut self, command: &str) { self.call(&Self::request(command), 0); }
    pub fn frame(&mut self) { self.call("C 1 0 0 0 0 32 0 0 0\n", 1); }
    /// A command for the game, while it draws a frame. Only then has it byte arrays.
    pub fn draw(&mut self, command: &str) { self.say(&format!("later {command}")); self.frame(); }
    pub fn surface(&mut self, width: u32, height: u32) { self.window += 1; let request = format!("C 3 {} {width} {height} 4 32 0 0 0 5\n", self.window); self.call(&request, 0); }
    /// What the game saw since the last time.
    pub fn seen(&mut self) -> Vec<String> {
        let text = fs::read_to_string(self.at("save/seen")).unwrap_or_default();
        let new = text.lines().skip(self.read).map(String::from).collect::<Vec<_>>();
        self.read += new.len();
        new
    }
    pub fn status(&mut self) -> ExitStatus {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() { return status; }
            assert!(Instant::now() < end, "the bridge does not end:\n{}", self.last_errors());
            sleep(Duration::from_millis(5));
        }
    }
    pub fn end(mut self) {
        self.write("END\n");
        for line in ["ASSET_END_ACK", "AUDIO_END_ACK", "GENERAL_END"] { self.expect(line); }
        assert!(self.status().success(), "{}", self.errors());
    }
    /// The bridge ends with this code, or with any error for 0, having said that.
    pub fn fails(mut self, code: i32, complaint: &str) {
        let status = self.status();
        assert!((status.code() == Some(code) || code == 0 && !status.success()) && self.errors().contains(complaint), "{status}, not {code}, and {complaint:?} is not in:\n{}", self.errors());
    }
}
impl Drop for Session { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }
