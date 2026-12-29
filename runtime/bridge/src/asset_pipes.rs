//! The pipes over which both sides get the app's files, and the one for sound. They have
//! fixed numbers, on which the programs agree: 3 to 6 here, then 3 and 4 in each side.
use std::{fs, io, os::{fd::{AsRawFd, FromRawFd, OwnedFd, RawFd}, unix::{fs::{FileTypeExt, MetadataExt}, process::CommandExt}}, process::Command};

const F_GETFL: i32 = 3;
const F_DUPFD_CLOEXEC: i32 = 1030;
const O_ACCMODE: i32 = 3;
const O_RDONLY: i32 = 0;
const O_WRONLY: i32 = 1;
const O_CLOEXEC: i32 = 0o2000000;
/// Above all the numbers that a side may get.
const ABOVE: i32 = 9;

extern "C" {
    fn fcntl(fd: i32, command: i32, ...) -> i32;
    fn pipe2(fds: *mut [RawFd; 2], flags: i32) -> i32;
    fn dup2(old: i32, new: i32) -> i32;
}

/// What a system call gave, or why it failed.
fn check(result: i32) -> io::Result<i32> { if result < 0 { Err(io::Error::last_os_error()) } else { Ok(result) } }
fn wrong<T>(why: &str) -> io::Result<T> { Err(io::Error::new(io::ErrorKind::InvalidInput, why)) }

/// One side's ends.
pub struct Endpoints { request: OwnedFd, reply: OwnedFd }

/// Which pipe this is, if it is one with this direction.
fn identify(fd: RawFd, access: i32) -> io::Result<(u64, u64)> {
    let state = fs::metadata(format!("/proc/self/fd/{fd}"))?;
    if !state.file_type().is_fifo() { return wrong("asset endpoint is not a pipe"); }
    // SAFETY: This only asks for a number.
    if check(unsafe { fcntl(fd, F_GETFL) })? & O_ACCMODE != access { return wrong("asset pipe direction mismatch"); }
    Ok((state.dev(), state.ino()))
}

/// A copy that no other program gets by accident, and that is in no side's way.
fn duplicate(fd: &OwnedFd) -> io::Result<OwnedFd> {
    // SAFETY: The descriptor is open.
    let copy = check(unsafe { fcntl(fd.as_raw_fd(), F_DUPFD_CLOEXEC, ABOVE) })?;
    // SAFETY: It is new, so nothing else owns it.
    Ok(unsafe { OwnedFd::from_raw_fd(copy) })
}

/// The pipes that this program was started with, for Java and for the app. This comes
/// before anything else opens a file.
pub fn take_inherited() -> io::Result<(Endpoints, Endpoints)> {
    let mut seen = Vec::new();
    for (fd, access) in [(3, O_WRONLY), (4, O_RDONLY), (5, O_WRONLY), (6, O_RDONLY)] {
        let pipe = identify(fd, access)?;
        if seen.contains(&pipe) { return wrong("asset pipe alias"); }
        seen.push(pipe);
    }
    // SAFETY: They are open, and nothing in this program owns them yet.
    let [java_request, java_reply, app_request, app_reply] = [3, 4, 5, 6].map(|fd| unsafe { OwnedFd::from_raw_fd(fd) });
    Ok((Endpoints { request: duplicate(&java_request)?, reply: duplicate(&java_reply)? }, Endpoints { request: duplicate(&app_request)?, reply: duplicate(&app_reply)? }))
}

fn pipe() -> io::Result<[OwnedFd; 2]> {
    let mut pair = [-1; 2];
    // SAFETY: There is room for both numbers.
    check(unsafe { pipe2(&mut pair, O_CLOEXEC) })?;
    // SAFETY: Both are new, so nothing else owns them.
    Ok(pair.map(|fd| unsafe { OwnedFd::from_raw_fd(fd) }))
}
/// Pipes to a service in this program: the side's ends, and the service's.
pub fn create_service() -> io::Result<(Endpoints, fs::File, fs::File)> {
    let [read_request, write_request] = pipe()?;
    let [read_reply, write_reply] = pipe()?;
    Ok((Endpoints { request: duplicate(&write_request)?, reply: duplicate(&read_reply)? }, read_request.into(), write_reply.into()))
}

impl Endpoints {
    /// Gives them to a program that will be started. This program's own copies go away with the command.
    pub fn install(self, command: &mut Command, request: RawFd, reply: RawFd) {
        let give = move || {
            for (from, to) in [(&self.request, request), (&self.reply, reply)] {
                // SAFETY: Neither number is of anything that the new program still needs.
                check(unsafe { dup2(from.as_raw_fd(), to) })?;
            }
            Ok(())
        };
        // SAFETY: Between fork and exec this only makes system calls, and allocates nothing.
        unsafe { command.pre_exec(give) };
    }
}
