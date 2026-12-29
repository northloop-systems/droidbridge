//! One of the two programs that talk with each other through this one.
use super::Result;
use ddb_fixture_jni::general as g;
use std::{ffi::OsString, io::{self, BufRead, BufReader, BufWriter, Read, Write}, process::{Child, ChildStdin, ChildStdout, Command, Stdio}};

/// More than any line without contents has.
const LONGEST: u64 = 384;

/// A program that ends with this one.
struct Program(Child);
impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub struct Side { program: Program, says: BufReader<ChildStdout>, hears: BufWriter<ChildStdin> }
impl Side {
    /// `prepare` may give the program more pipes. The command goes away after that, as it
    /// still holds the program's ends of them.
    pub fn start(line: &[OsString], prepare: impl FnOnce(&mut Command)) -> Result<Self> {
        let (program, arguments) = line.split_first().ok_or("empty command")?;
        let mut command = Command::new(program);
        command.args(arguments).stdin(Stdio::piped()).stdout(Stdio::piped());
        prepare(&mut command);
        let mut program = Program(command.spawn()?);
        let says = BufReader::new(program.0.stdout.take().ok_or("no output")?);
        let hears = BufWriter::new(program.0.stdin.take().ok_or("no input")?);
        Ok(Self { program, says, hears })
    }

    /// What it says next, or this problem.
    pub fn line(&mut self, problem: &'static str) -> Result<Vec<u8>> {
        let mut line = Vec::new();
        (&mut self.says).take(LONGEST).read_until(b'\n', &mut line)?;
        if line.pop() != Some(b'\n') { return Err(problem.into()); }
        Ok(line)
    }
    pub fn hear(&mut self, expected: &str) -> Result<()> {
        let mut line = String::new();
        (&mut self.says).take(LONGEST).read_line(&mut line)?;
        if line.strip_suffix('\n') != Some(expected) { return Err(format!("{line:?} instead of {expected:?}").into()); }
        Ok(())
    }
    /// Passes on so many hexadecimal digits. Nothing of them may end up in a log.
    pub fn pass(&mut self, to: &mut Self, digits: usize, problem: &'static str) -> Result<()> {
        let mut line = Vec::with_capacity(digits + 1);
        (&mut self.says).take(digits as u64 + 1).read_until(b'\n', &mut line)?;
        if line.pop() != Some(b'\n') || line.len() != digits || !line.iter().all(|&digit| g::hex_value(digit).is_some()) { return Err(problem.into()); }
        Ok(to.write(&line)?)
    }

    /// Adds a line to what it hears with the next flush.
    pub fn write(&mut self, line: &[u8]) -> io::Result<()> {
        self.hears.write_all(line)?;
        self.hears.write_all(b"\n")
    }
    pub fn flush(&mut self) -> io::Result<()> { self.hears.flush() }
    pub fn say(&mut self, line: &str) -> io::Result<()> { self.write(line.as_bytes())?; self.flush() }

    /// Hangs up. Gives what it still said, unless that is too much or it failed.
    pub fn finish(self, most: u64) -> Result<Option<Vec<u8>>> {
        let Self { mut program, says, hears } = self;
        drop(hears);
        let mut rest = Vec::new();
        says.take(most + 1).read_to_end(&mut rest)?;
        if rest.len() as u64 > most { return Ok(None); }
        Ok(program.0.wait()?.success().then_some(rest))
    }
}
