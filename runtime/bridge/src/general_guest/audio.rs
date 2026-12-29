//! Sound output. The game's FMOD engine mixes by itself, and expects the Java
//! class FMODAudioDevice to run a thread that asks for blocks of samples and
//! plays them. Here that thread hands them to a player outside the sandbox.
use super::{diag_class, diag_text, equals, threads, Env, Handle};
use core::{ffi::{c_char, c_void}, ptr, sync::atomic::{AtomicBool, AtomicPtr, Ordering}};
use ddb_system::{sleep, spawn, Block, File, Mutex, Once, Thread};

const CLASS: &[u8] = b"org/fmod/FMODAudioDevice\0";
#[derive(Clone, Copy, PartialEq)]
enum Do { Start, Stop, Ignore }
static METHODS: &[(&[u8], &[u8], Do)] = &[
    (b"start\0", b"()V\0", Do::Start),
    (b"stop\0", b"()V\0", Do::Stop),
    (b"close\0", b"()V\0", Do::Stop),
    // There is no microphone. FMOD only checks that these exist.
    (b"startAudioRecord\0", b"(III)I\0", Do::Ignore),
    (b"stopAudioRecord\0", b"()V\0", Do::Ignore),
];
/// Questions fmodGetInfo answers.
const RATE: i32 = 0;
const BLOCK_FRAMES: i32 = 1;
const MIXING: i32 = 3;
const CHANNELS: i32 = 4;

/// Each block is this header, then 16-bit samples.
fn header(rate: usize, channels: usize, bytes: usize) -> [u8; 12] {
    let words = [rate as u32, channels as u32, bytes as u32].map(u32::to_le_bytes);
    core::array::from_fn(|i| words[i / 4][i % 4])
}
const LONGEST: usize = 1 << 16;
/// Where the samples start, so that they are aligned for fast instructions.
const SAMPLES: usize = 16;

static GET_INFO: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static PROCESS: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static PIPE: Once<File> = Once::new();
static THREAD: Mutex<Option<Thread>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);

/// fmodProcess asks its JNI table only for the address of its buffer, whose
/// entry lies past the end of the bridge's own table.
const SLOTS: usize = 233;
const DIRECT_BUFFER_ADDRESS: usize = 230;
struct Table([Handle; SLOTS]);
// SAFETY: It never changes.
unsafe impl Sync for Table {}
static TABLE: Table = Table({
    let mut table = [unavailable as unsafe extern "system" fn() -> usize as Handle; SLOTS];
    table[DIRECT_BUFFER_ADDRESS] = address as unsafe extern "system" fn(*mut Env, Handle) -> Handle as Handle;
    table
});
unsafe extern "system" fn unavailable() -> usize { 0 }
unsafe extern "system" fn address(_: *mut Env, buffer: Handle) -> Handle { buffer }

pub(super) unsafe fn capture(class: Handle, name: *const c_char, function: Handle) {
    if !diag_class(class) || !equals(class.cast(), CLASS) { return; }
    if equals(name, b"fmodGetInfo\0") { GET_INFO.store(function, Ordering::Relaxed); }
    if equals(name, b"fmodProcess\0") { PROCESS.store(function, Ordering::Relaxed); }
}
/// Without a player there is no device, and the game runs silently.
pub(super) unsafe fn method(class: Handle, name: *const c_char, sig: *const c_char) -> Option<Handle> {
    if !diag_class(class) || !equals(class.cast(), CLASS) { return None; }
    let method = METHODS.iter().find(|m| equals(name, m.0) && equals(sig, m.1))?;
    PIPE.get_or(|| File::pipe(c"/ddb-live/audio")).map(|_| ptr::from_ref(method) as Handle)
}
/// Answer a void call, or report that the method is not one of these.
pub(super) unsafe fn call(method: Handle) -> bool {
    let Some(what) = METHODS.iter().find(|m| ptr::from_ref(*m) as Handle == method).map(|m| m.2) else { return false; };
    if what != Do::Ignore { stop(); }
    if what == Do::Start { start(); }
    true
}

unsafe fn start() {
    if GET_INFO.load(Ordering::Relaxed).is_null() || PROCESS.load(Ordering::Relaxed).is_null() { return; }
    RUNNING.store(true, Ordering::Release);
    let thread = spawn(run);
    if thread.is_none() {
        RUNNING.store(false, Ordering::Release);
        diag_text(b"audio thread not started\0".as_ptr().cast());
    }
    *THREAD.lock() = thread;
}
fn stop() {
    RUNNING.store(false, Ordering::Release);
    // The thread may use the app, which may ask for sound, so do not keep the lock.
    let thread = THREAD.lock().take();
    if let Some(thread) = thread { thread.join(); }
}
fn pause() { sleep(2_000_000); }

/// Send a whole block. The player takes them at the speed it plays, which sets
/// the pace of the mixer. If it stops taking them, sound is lost instead.
fn send(block: &[u8]) {
    let Some(pipe) = PIPE.get() else { return; };
    let (mut done, mut waited) = (0, 0);
    while done < block.len() && RUNNING.load(Ordering::Acquire) {
        if let Some(n @ 1..) = pipe.write(&block[done..]) { done += n; waited = 0; continue; }
        // Drop only a block that was not started, so that the next one follows.
        if done == 0 && waited >= 250 { return; }
        waited += 1;
        pause();
    }
}
fn run() {
    // SAFETY: `start` set everything that this uses, and `stop` waits for its end.
    unsafe { play() }
}
unsafe fn play() {
    // The mixer may call the game's own code, which expects an attached thread.
    if threads::enter().is_null() { diag_text(b"audio thread not attached\0".as_ptr().cast()); }
    let mut table = TABLE.0.as_ptr();
    let env: Handle = ptr::from_mut(&mut table).cast();
    let info: unsafe extern "system" fn(Handle, Handle, i32) -> i32 = core::mem::transmute(GET_INFO.load(Ordering::Relaxed));
    let process: unsafe extern "system" fn(Handle, Handle, Handle) -> i32 = core::mem::transmute(PROCESS.load(Ordering::Relaxed));
    let Some(mut block) = Block::<u8>::new(SAMPLES + LONGEST) else { return; };
    while RUNNING.load(Ordering::Acquire) {
        if info(env, ptr::null_mut(), MIXING) != 1 { pause(); continue; }
        let [rate, channels, frames] = [RATE, CHANNELS, BLOCK_FRAMES].map(|q| info(env, ptr::null_mut(), q).max(0) as usize);
        let bytes = frames.saturating_mul(channels).saturating_mul(2);
        if bytes == 0 || bytes > LONGEST { pause(); continue; }
        let header = header(rate, channels, bytes);
        block[SAMPLES - header.len()..SAMPLES].copy_from_slice(&header);
        process(env, ptr::null_mut(), block[SAMPLES..].as_mut_ptr().cast());
        send(&block[SAMPLES - header.len()..SAMPLES + bytes]);
    }
    // Let another thread use this attachment.
    threads::leave();
}
