//! `AAssetManager`: reading the app's own files. An app gets a manager for the Java
//! object that it was called with, and may use it and all it opened until it returns.
use crate::{broker::Broker, table::Table, Handle};
use core::{ffi::{c_char, c_void}, ptr, slice};
use ddb_system::{text, thread, Block, Mutex};

const LONGEST_PATH: usize = 1017;

struct Call { env: Handle, manager: Handle, thread: i32 }
// SAFETY: Java's references are only compared, never used as addresses.
unsafe impl Send for Call {}
struct Opened { id: u32, what: What }
enum What {
    File { length: u64, position: u64 },
    /// It keeps the name that the app got last.
    Folder(Block<u8>),
}
struct Assets { started: bool, broker: Option<Broker>, call: Table<Call, 1>, opened: Table<Opened, 4> }
static ASSETS: Mutex<Assets> = Mutex::new(Assets { started: false, broker: None, call: Table::new(3), opened: Table::new(4) });

impl Assets {
    /// If anything is wrong with the other side, this is the end of it.
    fn ask<T>(&mut self, work: impl FnOnce(&Broker) -> Option<T>) -> Option<T> {
        let answer = work(self.broker.as_ref()?);
        if answer.is_none() { self.broker = None; }
        answer
    }
    /// A file, with its length and the position in it.
    fn file(&mut self, handle: Handle) -> Option<(u32, u64, &mut u64)> {
        match self.opened.get(handle)? { Opened { id, what: What::File { length, position } } => Some((*id, *length, position)), _ => None }
    }
    fn folder(&mut self, handle: Handle) -> Option<(u32, &mut Block<u8>)> {
        match self.opened.get(handle)? { Opened { id, what: What::Folder(name) } => Some((*id, name)), _ => None }
    }
    fn keep(&mut self, id: u32, what: What) -> Option<Handle> {
        // The other side never gives the same number to two of them.
        if self.opened.iter_mut().any(|(_, other)| other.id == id) { self.broker = None; return None; }
        self.opened.insert(Opened { id, what })
    }
}

/// Start talking to the program with the files, once.
#[no_mangle]
pub extern "C" fn ddb_installed_asset_session_start() -> i32 {
    let mut assets = ASSETS.lock();
    if core::mem::replace(&mut assets.started, true) { return -1; }
    // SAFETY: The runtime starts this program with these files, and this happens once.
    assets.broker = unsafe { Broker::start() };
    if assets.broker.is_some() { 0 } else { -1 }
}
/// As above, for a runtime in which any thread may use the app's files at any time.
#[no_mangle]
pub extern "C" fn ddb_assets_open_to_all() -> i32 {
    if ddb_installed_asset_session_start() != 0 { return -1; }
    let everyone = Call { env: ptr::null_mut(), manager: ptr::null_mut(), thread: 0 };
    if ASSETS.lock().call.insert(everyone).is_some() { 0 } else { -1 }
}
/// Before a call that gives the app this `AssetManager` of Java.
#[no_mangle]
pub extern "C" fn ddb_installed_asset_scope_begin(env: Handle, manager: Handle) -> i32 {
    let mut assets = ASSETS.lock();
    if env.is_null() || manager.is_null() || assets.broker.is_none() { return -1; }
    if assets.call.insert(Call { env, manager, thread: thread() }).is_some() { 0 } else { -1 }
}
/// After that call. Closes everything that the app left open.
#[no_mangle]
pub extern "C" fn ddb_installed_asset_scope_end(env: Handle, manager: Handle) -> i32 {
    let mut assets = ASSETS.lock();
    let is_this = |call: &Call| (call.env, call.manager, call.thread) == (env, manager, thread());
    let Some(handle) = assets.call.iter_mut().find(|(_, call)| is_this(call)).map(|(handle, _)| handle) else { return -1; };
    assets.call.remove(handle);
    while let Some(Opened { id, .. }) = assets.opened.pop() { assets.ask(|broker| broker.close(id)); }
    if assets.broker.is_some() { 0 } else { -1 }
}
#[no_mangle]
pub extern "C" fn ddb_installed_asset_session_end() -> i32 {
    let mut assets = ASSETS.lock();
    if assets.call.is_full() { return -1; }
    if assets.broker.take().and_then(Broker::end).is_some() { 0 } else { -1 }
}

#[no_mangle]
pub extern "C" fn AAssetManager_fromJava(env: Handle, manager: Handle) -> Handle {
    let mut assets = ASSETS.lock();
    if assets.broker.is_none() { return ptr::null_mut(); }
    let mut calls = assets.call.iter_mut();
    if manager.is_null() { return ptr::null_mut(); }
    calls.find(|(_, call)| call.env.is_null() || (call.env, call.manager, call.thread) == (env, manager, thread())).map_or(ptr::null_mut(), |(handle, _)| handle)
}

/// A path within the app, if it is one.
///
/// # Safety
/// It is null or ends with a zero.
unsafe fn path<'a>(name: *const c_char) -> Option<&'a [u8]> {
    // SAFETY: The caller promises this.
    let (bytes, true) = (unsafe { text(name, LONGEST_PATH) })? else { return None; };
    let path = core::str::from_utf8(bytes).ok()?;
    let good = !path.contains(['\\', ':']) && !path.contains(char::is_control) && path.split('/').count() <= 32
        && !path.split('/').any(|part| matches!(part, "" | "." | ".."));
    (good || path.is_empty()).then_some(bytes)
}
/// # Safety
/// `name` is null or ends with a zero.
#[no_mangle]
pub unsafe extern "C" fn AAssetManager_open(manager: Handle, name: *const c_char, mode: i32) -> Handle {
    // SAFETY: The caller promises this.
    let Some(path) = (unsafe { path(name) }).filter(|path| !path.is_empty() && (0..=3).contains(&mode)) else { return ptr::null_mut(); };
    let mut assets = ASSETS.lock();
    if assets.call.get(manager).is_none() || assets.opened.is_full() { return ptr::null_mut(); }
    let file = assets.ask(|broker| broker.open(path)).flatten();
    file.and_then(|(id, length)| assets.keep(id, What::File { length, position: 0 })).unwrap_or(ptr::null_mut())
}
/// # Safety
/// `name` is null or ends with a zero.
#[no_mangle]
pub unsafe extern "C" fn AAssetManager_openDir(manager: Handle, name: *const c_char) -> Handle {
    // SAFETY: The caller promises this.
    let (Some(path), Some(name)) = (unsafe { path(name) }, Block::new(LONGEST_PATH + 1)) else { return ptr::null_mut(); };
    let mut assets = ASSETS.lock();
    if assets.call.get(manager).is_none() || assets.opened.is_full() { return ptr::null_mut(); }
    let folder = assets.ask(|broker| broker.open_folder(path)).flatten();
    folder.and_then(|id| assets.keep(id, What::Folder(name))).unwrap_or(ptr::null_mut())
}

/// Returns how much was read: less than asked for only at the end of the file.
///
/// # Safety
/// `to` has room for that many bytes.
#[no_mangle]
pub unsafe extern "C" fn AAsset_read(asset: Handle, to: *mut c_void, count: usize) -> i32 {
    let mut assets = ASSETS.lock();
    if assets.broker.is_none() || (to.is_null() && count != 0) { return -1; }
    let Some((id, length, position)) = assets.file(asset) else { return -1; };
    let start = *position;
    let count = count.min((length - start) as usize);
    if count == 0 { return 0; }
    // SAFETY: The caller promises that this is there, for nobody else during the call.
    let to = unsafe { slice::from_raw_parts_mut(to.cast::<u8>(), count) };
    let mut done = 0;
    while done < count {
        let Some(more) = assets.ask(|broker| broker.read(id, start + done as u64, &mut to[done..])) else { return -1; };
        done += more;
    }
    if let Some((.., position)) = assets.file(asset) { *position += done as u64; }
    done as i32
}
#[no_mangle]
pub extern "C" fn AAsset_seek64(asset: Handle, offset: i64, from: i32) -> i64 {
    let mut assets = ASSETS.lock();
    if assets.broker.is_none() { return -1; }
    let Some((_, length, position)) = assets.file(asset) else { return -1; };
    let origin = match from { 0 => 0, 1 => *position, 2 => length, _ => return -1 };
    let Some(next) = origin.checked_add_signed(offset).filter(|next| *next <= length) else { return -1; };
    *position = next;
    next as i64
}
#[no_mangle]
pub extern "C" fn AAsset_getLength64(asset: Handle) -> i64 { ASSETS.lock().file(asset).map_or(-1, |(_, length, _)| length as i64) }
#[no_mangle]
pub extern "C" fn AAsset_getRemainingLength64(asset: Handle) -> i64 { ASSETS.lock().file(asset).map_or(-1, |(_, length, position)| (length - *position) as i64) }
// An offset has 64 bits here either way.
#[no_mangle] pub extern "C" fn AAsset_seek(asset: Handle, offset: i64, from: i32) -> i64 { AAsset_seek64(asset, offset, from) }
#[no_mangle] pub extern "C" fn AAsset_getLength(asset: Handle) -> i64 { AAsset_getLength64(asset) }
#[no_mangle] pub extern "C" fn AAsset_getRemainingLength(asset: Handle) -> i64 { AAsset_getRemainingLength64(asset) }
#[no_mangle]
pub extern "C" fn AAsset_close(asset: Handle) {
    let mut assets = ASSETS.lock();
    if assets.file(asset).is_some() { close(&mut assets, asset); }
}
fn close(assets: &mut Assets, handle: Handle) {
    if let Some(Opened { id, .. }) = assets.opened.remove(handle) { assets.ask(|broker| broker.close(id)); }
}
// An app has to manage without these: a file here is neither in memory nor a file of its own.
#[no_mangle] pub extern "C" fn AAsset_getBuffer(_: Handle) -> *const c_void { ptr::null() }
#[no_mangle] pub extern "C" fn AAsset_isAllocated(_: Handle) -> i32 { 0 }
#[no_mangle] pub extern "C" fn AAsset_openFileDescriptor(_: Handle, _: *mut i64, _: *mut i64) -> i32 { -1 }
#[no_mangle] pub extern "C" fn AAsset_openFileDescriptor64(_: Handle, _: *mut i64, _: *mut i64) -> i32 { -1 }

/// The next name in a folder, or null after the last. It is valid until the next call
/// for this folder.
#[no_mangle]
pub extern "C" fn AAssetDir_getNextFileName(folder: Handle) -> *const c_char {
    let assets = &mut *ASSETS.lock();
    let (Some(broker), Some(Opened { id, what: What::Folder(name) })) = (&assets.broker, assets.opened.get(folder)) else { return ptr::null(); };
    let Some(count) = broker.next_name(*id, &mut name[..LONGEST_PATH]) else { assets.broker = None; return ptr::null(); };
    if count == 0 { return ptr::null(); }
    name[count] = 0;
    name.as_ptr().cast()
}
#[no_mangle]
pub extern "C" fn AAssetDir_rewind(folder: Handle) {
    let mut assets = ASSETS.lock();
    if let Some((id, _)) = assets.folder(folder) { assets.ask(|broker| broker.rewind(id)); }
}
#[no_mangle]
pub extern "C" fn AAssetDir_close(folder: Handle) {
    let mut assets = ASSETS.lock();
    if assets.folder(folder).is_some() { close(&mut assets, folder); }
}
