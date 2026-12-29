use command_fds::{CommandFdExt, FdMapping};
use std::{fs, io::{BufRead, BufReader, Read, Write}, net::Shutdown, os::unix::net::{UnixListener, UnixStream}, path::Path, process::{Child, Command, ExitStatus, Stdio}, thread, time::{Duration, Instant}};

pub const START: &str = "31535541";
pub const END: &str = "31455541";

/// Java or the app, as the supervisor sees it.
pub struct Side(BufReader<UnixStream>);
impl Side {
    pub fn say(&mut self, text: &str) { let _ = self.0.get_mut().write_all(text.as_bytes()); }
    pub fn hears(&mut self, text: &str) {
        for expected in text.lines() {
            let mut line = String::new();
            self.0.read_line(&mut line).unwrap_or_else(|error| panic!("{error} instead of {expected:?}"));
            assert_eq!(line.trim_end_matches('\n'), expected);
        }
    }
    pub fn hang_up(&mut self) { let _ = self.0.get_mut().shutdown(Shutdown::Write); }
    /// Nothing more was said to this side.
    fn is_done(&mut self) { let mut rest = String::new(); let _ = self.0.read_to_string(&mut rest); assert_eq!(rest, ""); }
}

pub struct Session { pub folder: tempfile::TempDir, child: Child, pub java: Side, pub app: Option<Side>, app_at: UnixListener }
pub struct Options<'a> { pub java_code: &'a str, pub app_code: &'a str, pub sound: &'a [&'a str] }
pub const USUAL: Options = Options { java_code: "0", app_code: "0", sound: &[START, END] };

/// Two classes with a method for each way in which a call can go.
pub const PLAN: &str = "2 14\ngame/A\ngame/B\n0 S none ()V\n0 S number (I)I\n0 S text (Ljava/lang/String;)V\n0 S two (ILjava/lang/String;Ljava/lang/String;J)V\n\
0 S give ()Ljava/lang/String;\n0 S same (Ljava/lang/String;)Ljava/lang/String;\n0 S bytes ([B)V\n0 S numbers ([I)[I\n0 S new ()[B\n\
0 I look (JLjava/lang/Class;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;\n0 S window (ILandroid/view/Surface;)Z\n0 S four (JJJJ)V\n1 I other (Lgame/A;)V\n0 S assets (Landroid/content/res/AssetManager;)I\n";

fn accept(at: &UnixListener) -> Side {
    at.set_nonblocking(true).unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok((socket, _)) = at.accept() {
            socket.set_nonblocking(false).unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
            return Side(BufReader::new(socket));
        }
        assert!(Instant::now() < end, "it did not start");
        thread::sleep(Duration::from_millis(2));
    }
}
pub fn supervisor(folder: &Path, arguments: &[&str], pipes: &[i32]) -> Child {
    let mut command = Command::new(env!("CARGO_BIN_EXE_supervisor"));
    command.args(arguments).current_dir(folder).stdin(Stdio::null()).stdout(fs::File::create(folder.join("out")).unwrap()).stderr(fs::File::create(folder.join("errors")).unwrap());
    // Those of the asset service: Java's request and response, then the app's.
    let [one, two] = [(); 2].map(|()| { let (a, b) = (rustix::pipe::pipe().unwrap(), rustix::pipe::pipe().unwrap()); [a.1, b.0] });
    let ends: Vec<_> = one.into_iter().chain(two).collect();
    let mappings = pipes.iter().zip(3..).map(|(&pipe, child_fd)| FdMapping { parent_fd: ends[pipe as usize].try_clone().unwrap(), child_fd }).collect();
    command.fd_mappings(mappings).unwrap();
    command.spawn().unwrap()
}
pub fn finish(child: &mut Child) -> ExitStatus {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(status) = child.try_wait().unwrap() { return status; }
        assert!(Instant::now() < end, "it does not end");
        thread::sleep(Duration::from_millis(2));
    }
}

impl Session {
    pub fn new(options: &Options) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let (java_at, app_at) = (UnixListener::bind(folder.path().join("java")).unwrap(), UnixListener::bind(folder.path().join("app")).unwrap());
        let side = env!("CARGO_BIN_EXE_side");
        let arguments = [&[side, "java", options.java_code, "--", side, "app", options.app_code][..], options.sound, &["--", "sound.wav"]].concat();
        let child = supervisor(folder.path(), &arguments, &[0, 1, 2, 3]);
        let java = accept(&java_at);
        Self { folder, child, java, app: None, app_at }
    }
    pub fn app(&mut self) -> &mut Side { self.app.get_or_insert_with(|| accept(&self.app_at)) }
    pub fn begin(options: &Options) -> Self {
        let mut session = Self::new(options);
        session.java.say(&format!("JVM_GENERAL\n{PLAN}"));
        session.app().hears(PLAN);
        session.app().say("GENERAL_READY\n");
        session.java.hears("REGISTER_GENERAL");
        session.java.say("GENERAL_BOUND\n");
        session.app().hears("START");
        session.java.hears("GENERAL_ACK");
        session
    }
    pub fn errors(&self) -> String { fs::read_to_string(self.folder.path().join("errors")).unwrap() }
    /// The app closes by itself.
    pub fn close(mut self, result: &str) -> Self {
        self.java.say("JVM_DONE\n");
        self.app().hears("END");
        self.app().say("ASSET_END_ACK\nAUDIO_END_ACK\nGENERAL_END\n");
        self.app().hang_up();
        self.java.hears("INSTALLED_ACK");
        self.java.say(result);
        self.java.hang_up();
        self
    }
    /// All went well. Gives what the supervisor said itself.
    pub fn succeeds(mut self) -> String {
        let status = finish(&mut self.child);
        assert!(status.success(), "{}", self.errors());
        self.java.is_done();
        self.app().is_done();
        fs::read_to_string(self.folder.path().join("out")).unwrap()
    }
    /// The supervisor ends both sides and says why.
    pub fn fails(mut self, complaint: &str) {
        let status = finish(&mut self.child);
        assert!(status.code() == Some(1) && self.errors().contains(complaint), "{status}, {complaint:?} is not in:\n{}", self.errors());
        // Their sockets close when they are gone.
        for side in [Some(&mut self.java), self.app.as_mut()].into_iter().flatten() { let _ = side.0.read_to_string(&mut String::new()).map_err(|error| assert_eq!(error.kind(), std::io::ErrorKind::ConnectionReset)); }
    }
}
impl Drop for Session { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }
