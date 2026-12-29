//! Shows the app's dialogs on the desktop. The Java side leaves its question in a
//! file, and gets the number of the button that was pressed in another.
use super::{run::{hidden, tied}, Result};
use rustix::fs::OFlags;
use std::{fs, io::{ErrorKind, Read}, os::unix::fs::OpenOptionsExt, path::{Path, PathBuf}, process::{Child, Command, Stdio}};

const LONGEST: u64 = 1 << 16;
const MOST_BUTTONS: usize = 16;

#[derive(Debug, PartialEq)]
struct Question { number: u32, title: String, buttons: Vec<String>, /** Text, and where it links to. */ pieces: Vec<(String, String)> }

/// The app is not trusted, so this is only what a dialog can hold.
fn parse(data: &[u8]) -> Result<Option<Question>> {
    if data.is_empty() { return Ok(None); }
    let clean = |text: &str| text.chars().filter(|c| *c == '\n' || !c.is_control()).collect::<String>();
    let text = std::str::from_utf8(data)?;
    let mut parts = text.strip_suffix('\0').ok_or("unfinished question")?.split('\0');
    let mut next = || parts.next().ok_or("short question");
    let (number, title, count) = (next()?.parse()?, clean(next()?), next()?.parse::<usize>()?);
    if count > MOST_BUTTONS { return Err("too many buttons".into()); }
    let buttons = (0..count).map(|_| next().map(|text| clean(text).replace('\n', " "))).collect::<std::result::Result<_, _>>()?;
    let mut pieces = Vec::new();
    while let Some(text) = parts.next() { pieces.push((clean(text), clean(parts.next().ok_or("a piece without its link")?))); }
    Ok(Some(Question { number, title, buttons, pieces }))
}

/// Text in the markup of Pango. Only web pages can be opened.
fn markup(pieces: &[(String, String)]) -> String {
    let escape = |text: &str| text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;");
    let all: String = pieces.iter().map(|(text, link)| {
        let web = ["https://", "http://"].iter().any(|start| link.get(..start.len()).is_some_and(|s| s.eq_ignore_ascii_case(start)));
        if web && !text.trim().is_empty() { format!("<a href=\"{}\">{}</a>", escape(link), escape(text)) } else { escape(text) }
    }).collect();
    // Zenity takes a backslash for the start of a special character.
    all.trim().replace('\\', "\\\\")
}

/// The window's title starts with the app's, so that nobody takes it for the system's.
fn command(question: &Question, app: &str) -> Command {
    let mut command = tied("zenity");
    let title = if question.title.is_empty() { app.into() } else { format!("{app}: {}", question.title.replace('\n', " ")) };
    command.args(["--question", "--switch", "--width=480"]).arg(format!("--title={title}")).arg(format!("--text={}", markup(&question.pieces)));
    for button in &question.buttons { command.arg(format!("--extra-button={button}")); }
    if question.buttons.is_empty() { command.arg("--extra-button=OK"); }
    command
}

/// Which button zenity says was pressed. Closing the window is none.
fn pressed(question: &Question, said: &str) -> i32 {
    let said = said.strip_suffix('\n').unwrap_or(said);
    question.buttons.iter().position(|button| button == said).and_then(|at| i32::try_from(at).ok()).unwrap_or(-1)
}

pub struct Dialogs { question: PathBuf, answers: PathBuf, app: String, last: Vec<u8>, shown: Option<(Question, Child)> }
impl Dialogs {
    pub fn new(questions: &Path, answers: &Path, app: &str) -> Self {
        Self { question: questions.join("question"), answers: answers.into(), app: app.into(), last: Vec::new(), shown: None }
    }

    /// Show a new question, take back an old one, and hand over an answer.
    pub fn tend(&mut self) -> Result<()> {
        if let Some((question, window)) = &mut self.shown {
            if window.try_wait()?.is_some() {
                let mut said = String::new();
                if let Some(out) = &mut window.stdout { out.take(LONGEST).read_to_string(&mut said)?; }
                let answer = format!("{} {}", question.number, pressed(question, &said));
                self.shown = None;
                fs::write(self.answers.join("answer.new"), answer)?;
                fs::rename(self.answers.join("answer.new"), self.answers.join("answer"))?;
            }
        }
        let data = self.read()?;
        if data == self.last { return Ok(()); }
        self.close();
        self.last = data;
        let Some(question) = parse(&self.last)? else { return Ok(()) };
        if hidden() { return Ok(()); }
        let window = command(&question, &self.app).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        self.shown = Some((question, window));
        Ok(())
    }

    /// The app could have put anything there, such as a link to another file.
    fn read(&self) -> Result<Vec<u8>> {
        let file = match fs::File::options().read(true).custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32).open(&self.question) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            file => file?,
        };
        let about = file.metadata()?;
        if !about.is_file() || about.len() > LONGEST { return Err("not a question".into()); }
        let mut data = Vec::new();
        file.take(LONGEST).read_to_end(&mut data)?;
        Ok(data)
    }

    fn close(&mut self) {
        if let Some((_, mut window)) = self.shown.take() { let _ = window.kill(); let _ = window.wait(); }
    }
}
impl Drop for Dialogs { fn drop(&mut self) { self.close(); } }

#[cfg(test)]
mod tests;
