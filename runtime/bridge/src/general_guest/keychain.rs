//! The key-value store behind EOSSDK's Keychain_ReadValue and
//! Keychain_WriteValue. Android keeps it in the app's private preferences; here
//! it is a file in the app's data directory, so an account survives a restart.
use super::{pool, Handle, Kept};
use core::{ffi::CStr, ptr};
use ddb_system::{Block, File, Mutex};

const PATH: &CStr = c"/tmp/.ddb-keychain";
const MAX: usize = 32;
const LONGEST: usize = 1 << 18;
struct Store { entries: [(Kept, Kept); MAX], count: usize, loaded: bool }
static STORE: Mutex<Store> = Mutex::new(Store { entries: [(Kept::NONE, Kept::NONE); MAX], count: 0, loaded: false });

impl Store {
    fn find(&self, key: Handle) -> Option<usize> { self.entries[..self.count].iter().position(|e| e.0.0 == key) }
    fn put(&mut self, key: Handle, value: Handle) -> bool {
        let i = self.find(key).unwrap_or(self.count);
        if i == MAX { return false; }
        self.entries[i] = (Kept(key), Kept(value));
        self.count = self.count.max(i + 1);
        true
    }
    /// The file holds NUL-terminated keys and values in turn.
    fn load(&mut self) -> Option<()> {
        if core::mem::replace(&mut self.loaded, true) { return None; }
        let file = File::open(PATH)?;
        let mut text = Block::<u8>::new(LONGEST)?;
        let size = file.read_all(&mut text);
        let mut texts = text[..size].split_inclusive(|b| *b == 0).map(|t| t.strip_suffix(b"\0").unwrap_or(t));
        while let (Some(key), Some(value)) = (texts.next(), texts.next()) {
            self.put(pool::intern_bytes(key)?, pool::intern_bytes(value)?);
        }
        Some(())
    }
}
/// The SDK reads an absent key as an empty string.
pub(super) fn get(key: Handle) -> Handle {
    let mut store = STORE.lock();
    store.load();
    store.find(key).map(|i| store.entries[i].1.0).or_else(|| pool::intern_bytes(b"")).unwrap_or(ptr::null_mut())
}
pub(super) unsafe fn set(key: Handle, value: Handle) -> bool {
    let mut store = STORE.lock();
    store.load();
    if !pool::contains(key) || !pool::contains(value) || !store.put(key, value) { return false; }
    let Some(file) = File::create(PATH) else { return false; };
    store.entries[..store.count].iter().flat_map(|e| [e.0, e.1]).all(|text| file.write_all(CStr::from_ptr(text.0.cast()).to_bytes_with_nul()))
}
