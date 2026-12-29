//! Sound output. The game's FMOD engine mixes by itself, and expects the Java
//! class FMODAudioDevice to run a thread that asks for blocks of samples and
//! plays them. Here that thread hands them to a player outside the sandbox.
use super::{classes, log::note, methods::{self, method, Method}, threads, workers, Env, Handle, Native, Registered};
use core::{ffi::{c_char, c_void, CStr}, ptr, sync::atomic::{AtomicBool, AtomicPtr, Ordering}};
use ddb_system::{sleep, spawn, Block, File, Mutex, Once, Thread};

const CLASS: &CStr = c"org/fmod/FMODAudioDevice";
#[derive(Clone, Copy, PartialEq)]
enum Do { Start, Stop, Ignore }
static METHODS: &[Method<Do>] = &[
    method(c"start", c"()V", Do::Start),
    method(c"stop", c"()V", Do::Stop),
    method(c"close", c"()V", Do::Stop),
    // There is no microphone. FMOD only checks that these exist.
    method(c"startAudioRecord", c"(III)I", Do::Ignore),
    method(c"stopAudioRecord", c"()V", Do::Ignore),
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

/// The buffer is not a Java object here, only its address.
unsafe extern "system" fn address(_: *mut Env, buffer: Handle) -> Handle { buffer }

pub(super) unsafe fn capture(native: &Registered) {
    if native.is(CLASS, c"fmodGetInfo", c"(I)I") { GET_INFO.store(native.function, Ordering::Relaxed); }
    if native.is(CLASS, c"fmodProcess", c"(Ljava/nio/ByteBuffer;)I") { PROCESS.store(native.function, Ordering::Relaxed); }
}
/// Without a player there is no device, and the game runs silently.
pub(super) unsafe fn method_id(class: Handle, name: *const c_char, signature: *const c_char) -> Option<Handle> {
    let method = classes::is(class, CLASS).then(|| methods::find(METHODS, name, signature)).flatten()?;
    PIPE.get_or(|| File::pipe(c"/ddb-live/audio")).map(|_| method)
}
/// Answer a void call, or report that the method is not one of these.
pub(super) unsafe fn call(method: Handle) -> bool {
    let Some(what) = methods::get(METHODS, method) else { return false; };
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
        note("audio thread not started");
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
    if threads::enter().is_null() { note("audio thread not attached"); }
    // The mixer only asks for the address of its buffer.
    let mut table = Native::empty();
    table.get_direct_buffer_address = Some(address);
    workers::fill(&mut table);
    let mut env = Env { slots: &table };
    let env = ptr::from_mut(&mut env);
    let info: unsafe extern "system" fn(*mut Env, Handle, i32) -> i32 = core::mem::transmute(GET_INFO.load(Ordering::Relaxed));
    let process: unsafe extern "system" fn(*mut Env, Handle, Handle) -> i32 = core::mem::transmute(PROCESS.load(Ordering::Relaxed));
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
