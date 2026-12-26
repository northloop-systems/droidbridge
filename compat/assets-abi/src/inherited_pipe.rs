//! Native side of DDB's dedicated two-descriptor asset capability.
//! The trusted DDB supervisor hands the guest its exact write/read pipe ends;
//! these functions never resolve a host pathname, file, or network endpoint.
use core::{
    cell::UnsafeCell,
    ffi::{c_int, c_void},
    ptr::{self, null_mut},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

use super::{attach, binding_matches, DirectoryOps, detach_asset_service, AssetOps, Detach};

const TX: c_int = 3;
const RX: c_int = 4;
const MAX_READ: usize = 128 * 1024;
const F_GETFL: c_int = 3;
const O_ACCMODE: c_int = 3;
const O_WRONLY: c_int = 1;
const O_RDONLY: c_int = 0;

extern "C" {
    fn read(fd: c_int, data: *mut c_void, len: usize) -> isize;
    fn write(fd: c_int, data: *const c_void, len: usize) -> isize;
    fn close(fd: c_int) -> c_int;
    fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    fn readlink(path: *const u8, data: *mut u8, len: usize) -> isize;
    fn signal(signal: c_int, handler: usize) -> usize;
}

struct Pipe {
    used: AtomicBool,
    active: AtomicBool,
    manager: AtomicUsize,
    scratch: UnsafeCell<[u8; MAX_READ]>,
}

// All callback use of scratch belongs to the one Scope lock in the parent
// module. Attach/detach only mutate atomics and transfer data on the two FDs.
unsafe impl Sync for Pipe {}

static PIPE: Pipe = Pipe {
    used: AtomicBool::new(false),
    active: AtomicBool::new(false),
    manager: AtomicUsize::new(0),
    scratch: UnsafeCell::new([0; MAX_READ]),
};

fn fail() {
    if PIPE.active.swap(false, Ordering::AcqRel) {
        // The supervisor allocated exactly these FDs to this capability.
        unsafe { close(TX); close(RX); }
    }
}

fn pipe_link(path: &[u8], dest: &mut [u8]) -> Option<usize> {
    // Read only the identity of fixed, already inherited descriptors.
    let n = unsafe { readlink(path.as_ptr(), dest.as_mut_ptr(), dest.len()) };
    let n = usize::try_from(n).ok().filter(|n| *n < dest.len())?;
    let digits = dest[..n].strip_prefix(b"pipe:[")?.strip_suffix(b"]")?;
    (!digits.is_empty() && digits.iter().all(u8::is_ascii_digit)).then_some(n)
}

fn expected_descriptors() -> bool {
    let tx = unsafe { fcntl(TX, F_GETFL) };
    let rx = unsafe { fcntl(RX, F_GETFL) };
    if tx < 0 || rx < 0 || tx & O_ACCMODE != O_WRONLY || rx & O_ACCMODE != O_RDONLY {
        return false;
    }
    let (mut tx_link, mut rx_link) = ([0u8; 64], [0u8; 64]);
    match (pipe_link(b"/proc/self/fd/3\0", &mut tx_link), pipe_link(b"/proc/self/fd/4\0", &mut rx_link)) {
        (Some(a), Some(b)) => tx_link[..a] != rx_link[..b],
        _ => false,
    }
}

fn outgoing(mut bytes: &[u8]) -> bool {
    if !PIPE.active.load(Ordering::Acquire) { return false; }
    while !bytes.is_empty() {
        let n = unsafe { write(TX, bytes.as_ptr().cast(), bytes.len()) };
        if n <= 0 || n as usize > bytes.len() { fail(); return false; }
        bytes = &bytes[n as usize..];
    }
    true
}

fn incoming(mut bytes: &mut [u8]) -> bool {
    if !PIPE.active.load(Ordering::Acquire) { return false; }
    while !bytes.is_empty() {
        let n = unsafe { read(RX, bytes.as_mut_ptr().cast(), bytes.len()) };
        if n <= 0 || n as usize > bytes.len() { fail(); return false; }
        bytes = &mut bytes[n as usize..];
    }
    true
}

fn is_context(context: *mut c_void) -> bool {
    context == ptr::addr_of!(PIPE).cast_mut().cast()
}

unsafe extern "C" fn file_open(context: *mut c_void, path: *const u8, len: usize, mode: i32, size: *mut u64) -> u32 {
    if !is_context(context) || path.is_null() || !(1..=1017).contains(&len) || !(0..=3).contains(&mode) || size.is_null() {
        return 0;
    }
    let [hi, lo] = (len as u16).to_be_bytes();
    let name = core::slice::from_raw_parts(path, len);
    let mut id = [0; 4];
    if !outgoing(&[1, hi, lo]) || !outgoing(name) || !incoming(&mut id) { return 0; }
    let id = u32::from_be_bytes(id);
    if id == 0 { return 0; }
    let mut length = [0; 8];
    if !incoming(&mut length) { return 0; }
    let length = u64::from_be_bytes(length);
    if length > 128 * 1024 * 1024 { fail(); return 0; }
    *size = length;
    id
}

unsafe extern "C" fn file_read(context: *mut c_void, handle: u32, offset: u64, output: *mut u8, len: usize) -> i32 {
    if !is_context(context) || handle == 0 || (output.is_null() && len != 0) || len > MAX_READ { return -1; }
    let mut request = [0u8; 17];
    request[0] = 2;
    request[1..5].copy_from_slice(&handle.to_be_bytes());
    request[5..13].copy_from_slice(&offset.to_be_bytes());
    request[13..17].copy_from_slice(&(len as u32).to_be_bytes());
    let mut reply = [0; 4];
    if !outgoing(&request) || !incoming(&mut reply) { return -1; }
    let got = u32::from_be_bytes(reply) as usize;
    if got > len { fail(); return -1; }
    if got != 0 {
        // Stage the bounded response under Scope's lock before mutating caller memory.
        let scratch = &mut (&mut *PIPE.scratch.get())[..got];
        if !incoming(scratch) { return -1; }
        ptr::copy_nonoverlapping(scratch.as_ptr(), output, got);
    }
    got as i32
}

unsafe extern "C" fn file_close(context: *mut c_void, handle: u32) -> i32 {
    if !is_context(context) || handle == 0 { return -1; }
    let [a, b, c, d] = handle.to_be_bytes();
    let mut reply = [0];
    if !outgoing(&[3, a, b, c, d]) || !incoming(&mut reply) || reply != [1] { fail(); return -1; }
    0
}

static OPS: AssetOps = AssetOps { version: 1, open: Some(file_open), read: Some(file_read), close: Some(file_close) };

// Start the authenticated, dedicated asset peer exactly once. Starting the
// transport does not authorize any Java object or public AAsset manager yet.
fn start_pipe() -> bool {
    if PIPE.used.swap(true, Ordering::AcqRel) || !expected_descriptors() {
        return false;
    }
    // POSIX SIGPIPE=13, SIG_IGN=1 on Linux and Android. A disconnected broker
    // must fail closed rather than terminate the worker with SIGPIPE.
    if unsafe { signal(13, 1) } == usize::MAX { return false; }
    PIPE.active.store(true, Ordering::Release);
    let mut magic = [0; 8];
    if !incoming(&mut magic) || &magic != b"DDBAST02" { fail(); return false; }
    true
}

fn finish_pipe() -> bool {
    if PIPE.manager.load(Ordering::Acquire) != 0 { return false; }
    let mut acknowledgement = [0];
    let ended = outgoing(&[0]) && incoming(&mut acknowledgement) && acknowledgement == [1];
    fail();
    ended
}

/// Legacy authored signed fixture: one reference and the entire peer are
/// attached/detached together. Its original control path is unchanged.
#[no_mangle]
pub unsafe extern "C" fn ddb_attach_inherited_asset_service(guest_java_asset: *mut c_void) -> *mut c_void {
    if guest_java_asset.is_null() || !start_pipe() { return null_mut(); }
    let manager = attach(null_mut(), guest_java_asset, ptr::addr_of!(PIPE).cast_mut().cast(), &OPS, Some(DIRS));
    if manager.is_null() { fail(); return null_mut(); }
    PIPE.manager.store(manager as usize, Ordering::Release);
    manager
}

#[no_mangle]
pub unsafe extern "C" fn ddb_detach_inherited_asset_service(manager: *mut c_void) -> i32 {
    if manager.is_null() || PIPE.manager.load(Ordering::Acquire) != manager as usize { return -1; }
    let Detach::Revoked(clean) = detach_asset_service(manager) else { return -1; };
    PIPE.manager.store(0, Ordering::Release);
    if !clean { fail(); return -1; }
    if finish_pipe() { 0 } else { -1 }
}

/// Trusted installed worker starts the peer before any AssetManager argument
/// can be admitted. The transport remains independent from JNI's stdio.
#[no_mangle]
pub extern "C" fn ddb_installed_asset_session_start() -> i32 {
    if start_pipe() { 0 } else { -1 }
}

/// # Safety
/// Only the trusted worker can designate a validated current-package Java
/// AssetManager JNI argument. No guest address is transferred to the host.
#[no_mangle]
pub unsafe extern "C" fn ddb_installed_asset_scope_begin(env: *mut c_void, java_asset: *mut c_void) -> i32 {
    if env.is_null() || java_asset.is_null() || !PIPE.active.load(Ordering::Acquire)
        || PIPE.manager.load(Ordering::Acquire) != 0 { return -1; }
    let manager = attach(env, java_asset, ptr::addr_of!(PIPE).cast_mut().cast(), &OPS, Some(DIRS));
    if manager.is_null() { fail(); return -1; }
    PIPE.manager.store(manager as usize, Ordering::Release);
    0
}

/// Release all real broker file/directory handles and revoke this manager's
/// token at the native-call boundary; keep only the authenticated peer for
/// future separately validated arguments.
#[no_mangle]
pub unsafe extern "C" fn ddb_installed_asset_scope_end(env: *mut c_void, java_asset: *mut c_void) -> i32 {
    let manager = ptr::without_provenance_mut(PIPE.manager.load(Ordering::Acquire));
    if !binding_matches(manager, env, java_asset) { return -1; }
    let Detach::Revoked(clean) = detach_asset_service(manager) else { return -1; };
    PIPE.manager.store(0, Ordering::Release);
    if !clean { fail(); return -1; }
    0
}

/// One terminal END/ack after every native call has closed its scope.
#[no_mangle]
pub extern "C" fn ddb_installed_asset_session_end() -> i32 {
    if finish_pipe() { 0 } else { -1 }
}

const DIRS: DirectoryOps = DirectoryOps {
    open: dir_open,
    next: dir_next,
    rewind: |id| dir_ack(7, id),
    close: |id| dir_ack(8, id),
};

fn dir_open(path: &[u8]) -> Result<u32, ()> {
    let [hi, lo] = (path.len() as u16).to_be_bytes();
    let mut id = [0; 4];
    if !outgoing(&[5, hi, lo]) || !outgoing(path) || !incoming(&mut id) {
        return Err(());
    }
    let id = u32::from_be_bytes(id);
    if id != 0 && !(1 << 30..=i32::MAX as u32).contains(&id) {
        fail();
        return Err(());
    }
    Ok(id)
}

fn dir_request(op: u8, id: u32) -> bool {
    let [a, b, c, d] = id.to_be_bytes();
    outgoing(&[op, a, b, c, d])
}

fn dir_ack(op: u8, id: u32) -> bool {
    let mut reply = [0];
    if dir_request(op, id) && incoming(&mut reply) && reply == [1] { return true; }
    fail();
    false
}

fn dir_next(id: u32, buffer: &mut [u8]) -> Result<usize, ()> {
    let mut size = [0; 2];
    if !dir_request(6, id) || !incoming(&mut size) { return Err(()); }
    let n = u16::from_be_bytes(size) as usize;
    if n == 0 { return Ok(0); }
    if n <= buffer.len() && incoming(&mut buffer[..n]) {
        if let Ok(name) = core::str::from_utf8(&buffer[..n]) {
            if !matches!(name, "." | "..") && !name.contains(['/', '\\', ':'])
                && !name.chars().any(char::is_control) {
                return Ok(n);
            }
        }
    }
    fail();
    Err(())
}
