//! Tells the user what is happening: in the terminal, or in a small window when
//! started from the applications menu.
use std::{env, io::{IsTerminal, Write}, process::{Child, Command, Stdio}, time::{Duration, Instant}};

pub struct Progress { window: Option<Child>, terminal: bool, text: String, last: Instant }

fn graphical() -> bool {
    !std::io::stderr().is_terminal() && !crate::run::hidden() && (env::var_os("DISPLAY").is_some() || env::var_os("WAYLAND_DISPLAY").is_some())
}

impl Progress {
    pub fn new() -> Self { Self { window: None, terminal: std::io::stderr().is_terminal(), text: String::new(), last: Instant::now() } }

    pub fn say(&mut self, text: &str) {
        self.text = text.into();
        if self.terminal { eprint!("\r\x1b[K"); }
        eprintln!("{text}");
        if self.window.is_none() && graphical() {
            self.window = Command::new("zenity").args(["--progress", "--title=Among Us", "--width=420", "--no-cancel", "--pulsate"])
                .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
        }
        self.show(&format!("# {text}\n"));
    }

    pub fn part(&mut self, done: u64, total: u64) {
        if self.last.elapsed() < Duration::from_millis(200) || total == 0 { return; }
        self.last = Instant::now();
        let percent = (done * 100 / total).min(99);
        let text = format!("{} of {} MB", done / 1_000_000, total / 1_000_000);
        if self.terminal { eprint!("\r\x1b[K  {percent}%  {text}"); let _ = std::io::stderr().flush(); }
        self.show(&format!("{percent}\n# {}: {text}\n", self.text));
    }

    fn show(&mut self, line: &str) { if let Some(pipe) = self.window.as_mut().and_then(|w| w.stdin.as_mut()) { let _ = pipe.write_all(line.as_bytes()); } }

    pub fn hide(&mut self) { if let Some(mut window) = self.window.take() { let _ = window.kill(); let _ = window.wait(); } }
}

impl Drop for Progress { fn drop(&mut self) { self.hide(); } }

pub fn fail(text: &str) {
    eprintln!("{text}");
    if graphical() { let _ = Command::new("zenity").args(["--error", "--no-markup", "--title=Among Us", "--text", text]).stderr(Stdio::null()).status(); }
}
