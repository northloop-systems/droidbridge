//! Starts the app's Java side and its ARM64 side, and carries what they say to each other.
use std::{env, ffi::OsString, io::{self, BufRead, Read}, path::Path, process::{Child, Command, Stdio}};

mod asset_pipes;
mod audio_transport;
mod general_supervisor;
mod graphics_transport;
mod persistent_graphics;

/// A program that ends with this one.
struct Peer(Child);
impl Drop for Peer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
impl Peer {
    /// Takes the command, as that still holds the other ends of the program's pipes.
    fn start(mut command: Command) -> io::Result<Self> {
        Ok(Self(command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?))
    }
}

fn command(line: &[OsString]) -> io::Result<Command> {
    let (program, arguments) = line.split_first().ok_or_else(|| io::Error::other("empty command"))?;
    let mut command = Command::new(program);
    command.args(arguments);
    Ok(command)
}

/// The next line must be this one.
fn read(reader: &mut impl BufRead, expected: &str) -> io::Result<()> {
    let mut line = String::new();
    reader.take(80).read_line(&mut line)?;
    if line != expected { return Err(io::Error::new(io::ErrorKind::InvalidData, format!("{line:?} instead of {expected:?}"))); }
    Ok(())
}

/// JAVA ... -- APP ... -- GRAPHICS_HOST RENDERER FRAMES SOUND
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let mut parts = arguments.split(|argument| argument == "--");
    let (Some(java), Some(guest), Some([host, renderer, frames, sound]), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Err("Usage: supervisor JAVA ... -- APP ... -- GRAPHICS_HOST RENDERER FRAMES SOUND".into());
    };
    let endpoints = asset_pipes::take_inherited()?;
    general_supervisor::run(java, guest, endpoints, &[host.clone(), renderer.clone()], Path::new(frames), Path::new(sound))
}
