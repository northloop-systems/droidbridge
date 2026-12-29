//! Stands in for Java or for the app: passes on what the test says, and what it hears.
//! SOCKET [CODE [SOUND ...]]: ends with the code when the test hangs up. Sound is in
//! hexadecimal digits, and each part of it waits for an answer.
use std::{env, fs::File, io::{self, Read, Write}, net::Shutdown, os::{fd::FromRawFd, unix::net::UnixStream}, process::exit, thread};

fn copy(mut from: impl Read, mut to: impl Write) {
    let mut buffer = [0; 1 << 16];
    while let Ok(count @ 1..) = from.read(&mut buffer) { if to.write_all(&buffer[..count]).and_then(|()| to.flush()).is_err() { break; } }
}

fn main() {
    let mut arguments = env::args().skip(1);
    let test = UnixStream::connect(arguments.next().unwrap()).unwrap();
    let code = arguments.next().map_or(0, |code| code.parse().unwrap());
    let is_pipe = |fd: i32| std::fs::read_link(format!("/proc/self/fd/{fd}")).is_ok_and(|to| to.to_str().unwrap().starts_with("pipe:"));
    let pipes: Vec<_> = (3..12).filter(|&fd| is_pipe(fd)).collect();
    let sound: Vec<_> = arguments.collect();
    eprintln!("pipes {pipes:?}");
    if !sound.is_empty() {
        // SAFETY: The supervisor gives the app these two, and nothing else here has them.
        let (mut output, mut input) = unsafe { (File::from_raw_fd(5), File::from_raw_fd(6)) };
        for part in sound {
            let bytes: Vec<_> = (0..part.len()).step_by(2).map(|i| u8::from_str_radix(&part[i..i + 2], 16).unwrap()).collect();
            let mut answer = [9; 4];
            if output.write_all(&bytes).and_then(|()| input.read_exact(&mut answer)).is_err() { break; }
            eprintln!("sound {answer:?}");
        }
    }
    let (to_test, from_test) = (test.try_clone().unwrap(), test.try_clone().unwrap());
    thread::spawn(move || { copy(io::stdin(), &to_test); let _ = to_test.shutdown(Shutdown::Write); });
    copy(from_test, io::stdout());
    exit(code);
}
