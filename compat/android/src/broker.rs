//! The other side of the pipes that lead to the app's own files: the program that
//! reads them from its packages, which were checked before.
//!
//! Each request starts with what to do. Numbers have their highest byte first.
use ddb_system::{ignore_broken_pipes, pipe_number, File};

/// The most that is read at once.
const MOST: usize = 128 * 1024;
const LARGEST: u64 = 256 * 1024 * 1024;
/// Numbers of folders. Smaller ones are files.
const FOLDERS: core::ops::RangeInclusive<u32> = 1 << 30..=i32::MAX as u32;
#[derive(Clone, Copy)]
#[repr(u8)]
enum Do { End = 0, Open = 1, Read = 2, Close = 3, OpenFolder = 5, NextName = 6, Rewind = 7, CloseFolder = 8 }

/// Each function returns `None` if the other side is gone or its answer makes no
/// sense. Nothing can be trusted after that.
pub struct Broker { requests: File, answers: File }
impl Broker {
    /// # Safety
    /// Files 3 and 4 are for this if they are pipes, and nothing else uses them.
    pub unsafe fn start() -> Option<Self> {
        if pipe_number(3)? == pipe_number(4)? { return None; }
        // SAFETY: The caller promises this.
        let requests = unsafe { File::inherited(3) };
        // SAFETY: As above.
        let answers = unsafe { File::inherited(4) };
        ignore_broken_pipes();
        let broker = Self { requests, answers };
        (broker.answer()? == *b"DDBAST02").then_some(broker)
    }
    fn ask(&self, what: Do, about: &[u8]) -> Option<()> {
        (self.requests.write_all(&[what as u8]) && self.requests.write_all(about)).then_some(())
    }
    fn answer<const N: usize>(&self) -> Option<[u8; N]> {
        let mut bytes = [0; N];
        self.answers.read_exact(&mut bytes).then_some(bytes)
    }
    fn done(&self) -> Option<()> { (self.answer()? == [1]).then_some(()) }
    fn ask_path(&self, what: Do, path: &[u8]) -> Option<u32> {
        self.ask(what, &u16::try_from(path.len()).ok()?.to_be_bytes())?;
        if !self.requests.write_all(path) { return None; }
        self.answer().map(u32::from_be_bytes)
    }

    /// The number of a file and its size, or nothing if there is none.
    pub fn open(&self, path: &[u8]) -> Option<Option<(u32, u64)>> {
        let id = self.ask_path(Do::Open, path)?;
        if id == 0 { return Some(None); }
        let length = u64::from_be_bytes(self.answer()?);
        (length <= LARGEST).then_some(Some((id, length)))
    }
    /// Read a part of a file that is there. Returns how much came.
    pub fn read(&self, id: u32, position: u64, to: &mut [u8]) -> Option<usize> {
        let most = to.len().min(MOST);
        let mut about = [0; 16];
        about[..4].copy_from_slice(&id.to_be_bytes());
        about[4..12].copy_from_slice(&position.to_be_bytes());
        about[12..].copy_from_slice(&(most as u32).to_be_bytes());
        self.ask(Do::Read, &about)?;
        let count = u32::from_be_bytes(self.answer()?) as usize;
        ((1..=most).contains(&count) && self.answers.read_exact(&mut to[..count])).then_some(count)
    }
    /// The number of a folder, or nothing if there is none.
    pub fn open_folder(&self, path: &[u8]) -> Option<Option<u32>> {
        match self.ask_path(Do::OpenFolder, path)? { 0 => Some(None), id => FOLDERS.contains(&id).then_some(Some(id)) }
    }
    /// The size of the next name in a folder, zero after the last one.
    pub fn next_name(&self, id: u32, to: &mut [u8]) -> Option<usize> {
        self.ask(Do::NextName, &id.to_be_bytes())?;
        let count = usize::from(u16::from_be_bytes(self.answer()?));
        let name = to.get_mut(..count)?;
        if !self.answers.read_exact(name) { return None; }
        let name = core::str::from_utf8(name).ok()?;
        (!matches!(name, "." | "..") && !name.contains(['/', '\\', ':']) && !name.contains(char::is_control)).then_some(count)
    }
    pub fn rewind(&self, id: u32) -> Option<()> { self.ask(Do::Rewind, &id.to_be_bytes())?; self.done() }
    /// Close a file or a folder.
    pub fn close(&self, id: u32) -> Option<()> {
        self.ask(if FOLDERS.contains(&id) { Do::CloseFolder } else { Do::Close }, &id.to_be_bytes())?;
        self.done()
    }
    pub fn end(self) -> Option<()> { self.ask(Do::End, &[])?; self.done() }
}
