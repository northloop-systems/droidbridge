//! Fixed, owned Linux pipe endpoints for the two isolated asset clients.
use std::{
    fs, io, os::{fd::{AsRawFd, FromRawFd, OwnedFd, RawFd}, unix::{fs::{FileTypeExt, MetadataExt}, process::CommandExt}},
    process::Command,
};

const F_GETFL: i32 = 3;
const F_DUPFD_CLOEXEC: i32 = 1030;
const O_ACCMODE: i32 = 3;
const O_RDONLY: i32 = 0;
const O_WRONLY: i32 = 1;

extern "C" {
    fn fcntl(fd: i32, command: i32, ...) -> i32;
    fn pipe2(fds: *mut i32, flags: i32) -> i32;
    fn dup2(old: i32, new: i32) -> i32;
}

pub struct Endpoints {
    request: OwnedFd,
    reply: OwnedFd,
}

fn valid(fd: RawFd, access: i32) -> io::Result<(u64, u64)> {
    // FIFO metadata is checked on the nominated open descriptor, never on a
    // path accepted from a package. Alternatives like sockets aren't admitted.
    let state = fs::metadata(format!("/proc/self/fd/{fd}"))?;
    if !state.file_type().is_fifo() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "asset endpoint is not a pipe"));
    }
    let flags = unsafe { fcntl(fd, F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    if flags & O_ACCMODE != access {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "asset pipe direction mismatch"));
    }
    Ok((state.dev(), state.ino()))
}

fn duplicate(fd: &OwnedFd) -> io::Result<OwnedFd> {
    let copy = unsafe { fcntl(fd.as_raw_fd(), F_DUPFD_CLOEXEC, 9i32) };
    if copy < 0 { return Err(io::Error::last_os_error()); }
    // fcntl returned an independent locally owned copy.
    Ok(unsafe { OwnedFd::from_raw_fd(copy) })
}

/// Called at supervisor entry, before it creates any children or stdio pipes.
/// The trusted orchestrator transfers ownership of this exact fixed layout.
pub fn take_inherited() -> io::Result<(Endpoints, Endpoints)> {
    let mut seen = [(0, 0); 4];
    for (i, (fd, access)) in [(3, O_WRONLY), (4, O_RDONLY), (5, O_WRONLY), (6, O_RDONLY)].into_iter().enumerate() {
        let inode = valid(fd, access)?;
        if seen[..i].contains(&inode) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "asset pipe alias"));
        }
        seen[i] = inode;
    }
    // The explicitly enabled fixture mode owns FDs 3..6. Retain only
    // close-on-exec copies above the child target slots before spawning.
    let [jr, jp, ar, ap] = unsafe { [3, 4, 5, 6].map(|fd| OwnedFd::from_raw_fd(fd)) };
    let jvm = Endpoints { request: duplicate(&jr)?, reply: duplicate(&jp)? };
    let arm = Endpoints { request: duplicate(&ar)?, reply: duplicate(&ap)? };
    drop((jr, jp, ar, ap));
    Ok((jvm, arm))
}

/// One private service peer created by the trusted supervisor. The child
/// only inherits request-write/reply-read; the host owns the opposite pair.
pub fn create_service() -> io::Result<(Endpoints, fs::File, fs::File)> {
    fn pipe() -> io::Result<[OwnedFd; 2]> {
        let mut pair = [-1; 2];
        // Linux O_CLOEXEC means no ambient descriptor inheritance.
        if unsafe { pipe2(pair.as_mut_ptr(), 0x80000) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(unsafe { pair.map(|fd| OwnedFd::from_raw_fd(fd)) })
    }
    let [read_request, write_request] = pipe()?;
    let [read_reply, write_reply] = pipe()?;
    let peer = Endpoints { request: duplicate(&write_request)?, reply: duplicate(&read_reply)? };
    Ok((peer, fs::File::from(read_request), fs::File::from(write_reply)))
}

impl Endpoints {
    pub fn install(self, command: &mut Command) { self.install_at(command, 3, 4); }

    pub fn install_at(self, command: &mut Command, request: RawFd, reply: RawFd) {
        // Command prepares ordinary stdio before pre_exec. Our copies are
        // deliberately above both target slots and are closed on successful
        // exec, including endpoints owned by the other child.
        unsafe {
            command.pre_exec(move || {
                if dup2(self.request.as_raw_fd(), request) < 0 || dup2(self.reply.as_raw_fd(), reply) < 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }
}
