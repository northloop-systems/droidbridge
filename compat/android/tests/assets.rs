//! Runs an app that reads its own files, with a stand-in for the program that has them.
#![allow(clippy::unwrap_used)]
use command_fds::{CommandFdExt, FdMapping};
use std::{collections::BTreeMap, fs::File, io::{Read, Write}, process::{Command, Stdio}, thread};

/// For reading and for writing. No other program gets these.
fn pipe() -> (File, File) { let (from, to) = rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC).unwrap(); (from.into(), to.into()) }
const START: u8 = 255;
/// Answers to one kind of request with these bytes and then ends, if it is not `None`.
/// The number says how many right answers of that kind come before.
type Wrong = Option<(u8, usize, Vec<u8>)>;

struct Service { from: File, to: File, wrong: Wrong, seen: Vec<u8> }
impl Service {
    fn number<const N: usize>(&mut self) -> [u8; N] { let mut bytes = [0; N]; self.from.read_exact(&mut bytes).unwrap(); bytes }
    fn path(&mut self) -> String {
        let mut path = vec![0; u16::from_be_bytes(self.number()).into()];
        self.from.read_exact(&mut path).unwrap();
        String::from_utf8(path).unwrap()
    }
    /// Returns whether it goes on.
    fn answer(&mut self, what: u8, bytes: &[u8]) -> bool {
        let before = self.seen.iter().filter(|seen| **seen == what).count();
        self.seen.push(what);
        let wrong = self.wrong.take_if(|(when, right, _)| (*when, *right) == (what, before));
        // The app may stop reading at the first wrong byte.
        let sent = self.to.write_all(wrong.as_ref().map_or(bytes, |(.., bytes)| bytes));
        if wrong.is_none() { sent.unwrap(); }
        wrong.is_none()
    }
    fn run(mut self) -> Vec<u8> {
        let bulk: Vec<u8> = (0..1_000_000u32).map(|i| (i % 251) as u8).collect();
        let files = BTreeMap::from([("base.txt", &b"base"[..]), ("split/bulk.bin", &bulk), ("split/only.txt", b"LDDB!")]);
        let (mut open, mut folders, mut last) = (BTreeMap::new(), BTreeMap::new(), (0, 1 << 30));
        let mut goes_on = self.answer(START, b"DDBAST02");
        let mut what = [0];
        while goes_on && self.from.read(&mut what).unwrap() == 1 {
            let mut bytes = Vec::new();
            match what[0] {
                0 => { assert!(open.is_empty() && folders.is_empty()); self.answer(0, &[1]); break; }
                1 => match files.get(self.path().as_str()) {
                    None => bytes.extend([0; 4]),
                    Some(file) => {
                        last.0 += 1;
                        open.insert(last.0, *file);
                        bytes.extend(u32::to_be_bytes(last.0));
                        bytes.extend((file.len() as u64).to_be_bytes());
                    }
                },
                2 => {
                    let (id, start, count) = (u32::from_be_bytes(self.number()), u64::from_be_bytes(self.number()) as usize, u32::from_be_bytes(self.number()) as usize);
                    assert!((1..=1 << 17).contains(&count));
                    // Less than asked for, now and then.
                    let part = &open[&id][start..start + count.min(100_000)];
                    bytes.extend((part.len() as u32).to_be_bytes());
                    bytes.extend(part);
                }
                3 => { open.remove(&u32::from_be_bytes(self.number())).unwrap(); bytes.push(1); }
                5 => match self.path().as_str() {
                    folder @ ("" | "split") => {
                        let names = if folder.is_empty() { &["base.txt"][..] } else { &["bulk.bin", "only.txt"] };
                        folders.insert(last.1, (names, 0));
                        bytes.extend(u32::to_be_bytes(last.1));
                        last.1 += 1;
                    }
                    _ => bytes.extend([0; 4]),
                },
                what => {
                    let id = u32::from_be_bytes(self.number());
                    let (names, place) = folders.get_mut(&id).unwrap();
                    match what {
                        6 => { let name = names.get(*place).unwrap_or(&""); *place += 1; bytes.extend((name.len() as u16).to_be_bytes()); bytes.extend(name.as_bytes()); }
                        7 => { *place = 0; bytes.push(1); }
                        8 => { folders.remove(&id); bytes.push(1); }
                        _ => panic!("request {what}"),
                    }
                }
            }
            assert!(open.len() + folders.len() <= 4);
            goes_on = self.answer(what[0], &bytes);
        }
        self.seen
    }
}

/// Returns what the app said, and which requests came.
fn app(wrong: Wrong) -> (String, Vec<u8>) {
    let ((from, requests), (answers, to)) = (pipe(), pipe());
    let mut command = Command::new(env!("CARGO_BIN_EXE_asset-app"));
    if wrong.is_some() { command.arg("wrong"); }
    command.fd_mappings(vec![FdMapping { parent_fd: requests.into(), child_fd: 3 }, FdMapping { parent_fd: answers.into(), child_fd: 4 }]).unwrap();
    let child = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    drop(command);
    let service = thread::spawn(|| Service { from, to, wrong, seen: Vec::new() }.run());
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    (String::from_utf8(output.stdout).unwrap().trim().into(), service.join().unwrap())
}

#[test]
fn files_and_folders_are_read() {
    let (said, seen) = app(None);
    assert_eq!((said.as_str(), seen.first(), seen.last()), ("all assets are as they should be", Some(&START), Some(&0)));
}

#[test]
fn a_wrong_answer_is_the_end() {
    let folder = |id: u32| id.to_be_bytes().to_vec();
    let file = |id: u32, length: u64| [&id.to_be_bytes()[..], &length.to_be_bytes()].concat();
    let part = |count: u32, bytes: &[u8]| [&count.to_be_bytes()[..], bytes].concat();
    let name = |name: &[u8]| [&(name.len() as u16).to_be_bytes()[..], name].concat();
    for (what, when, bytes) in [
        ("start", START, vec![]), ("start", START, b"DDBAST0".to_vec()), ("start", START, b"DDBAST01".to_vec()),
        ("open", 1, vec![]), ("open", 1, file(1, 5)[..11].to_vec()), ("open", 1, file(1, (1 << 28) + 1)),
        ("read", 2, vec![0; 3]), ("read", 2, part(0, b"")), ("read", 2, part(6, b"LDDB!!")), ("read", 2, part(5, b"LDDB")), ("read", 2, part(u32::MAX, b"")),
        ("folder", 5, vec![0; 3]), ("folder", 5, folder(1)), ("folder", 5, folder(1 << 31)), ("folder", 5, folder((1 << 30) - 1)),
        ("name", 6, vec![0]), ("name", 6, name(b"..")), ("name", 6, name(b".")), ("name", 6, name(b"a/b")), ("name", 6, name(b"a\\b")), ("name", 6, name(b"a:b")),
        ("name", 6, name(b"a\nb")), ("name", 6, name(b"\xff")), ("name", 6, name(&[b'x'; 1018])), ("name", 6, name(b"abc")[..4].to_vec()),
        ("rewind", 7, vec![]), ("rewind", 7, vec![0]), ("close folder", 8, vec![2]), ("close folder", 8, vec![]), ("close", 3, vec![0]), ("close", 3, vec![]),
        ("end", 0, vec![]), ("end", 0, vec![0]),
    ] {
        let (said, seen) = app(Some((when, 0, bytes.clone())));
        assert_eq!((said.as_str(), seen.last()), (what, Some(&when)), "{bytes:?}");
    }
    assert_eq!(app(Some((1, 1, file(1, 4)))).0, "open again", "this one is open already");
    assert_eq!(app(Some((9, 0, vec![]))).0, "nothing");
}

#[test]
fn it_needs_two_pipes() {
    let start = |mappings| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_asset-app"));
        command.arg("wrong").fd_mappings(mappings).unwrap();
        String::from_utf8(command.output().unwrap().stdout).unwrap()
    };
    let file = || File::open("/dev/null").unwrap().into();
    let ends = || { let (from, to) = pipe(); (from.into(), to.into()) };
    let (from, to) = ends();
    assert_eq!(start(vec![FdMapping { parent_fd: to, child_fd: 3 }, FdMapping { parent_fd: from, child_fd: 4 }]), "start\n", "the same pipe");
    let (from, _to) = ends();
    assert_eq!(start(vec![FdMapping { parent_fd: file(), child_fd: 3 }, FdMapping { parent_fd: from, child_fd: 4 }]), "start\n");
    let (_from, to) = ends();
    assert_eq!(start(vec![FdMapping { parent_fd: to, child_fd: 3 }, FdMapping { parent_fd: file(), child_fd: 4 }]), "start\n");
}
