//! Sound output. The game's FMOD engine mixes by itself, and expects the Java
//! class FMODAudioDevice to run a thread that asks for blocks of samples and
//! plays them. Here that thread hands them to a player outside the sandbox.
use super::{diag_class, diag_text, equals, threads, Env, Handle};
use core::{ffi::c_char, ptr, sync::atomic::{AtomicBool, Ordering}};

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
#[repr(C)]
struct Header { rate: u32, channels: u32, bytes: u32 }
const LONGEST: usize = 1 << 16;
#[repr(C, align(16))]
struct Block { unused: u32, header: Header, samples: [u8; LONGEST] }
static mut BLOCK: Block = Block { unused: 0, header: Header { rate: 0, channels: 0, bytes: 0 }, samples: [0; LONGEST] };

static mut GET_INFO: Handle = ptr::null_mut();
static mut PROCESS: Handle = ptr::null_mut();
static mut PIPE: i32 = -1;
static mut THREAD: usize = 0;
static RUNNING: AtomicBool = AtomicBool::new(false);

/// fmodProcess asks its JNI table only for the address of its buffer, whose
/// entry lies past the end of the bridge's own table.
const SLOTS: usize = 233;
const DIRECT_BUFFER_ADDRESS: usize = 230;
static mut TABLE: [Handle; SLOTS] = [ptr::null_mut(); SLOTS];
static mut ENV: *const Handle = ptr::null();
unsafe extern "system" fn unavailable() -> usize { 0 }
unsafe extern "system" fn address(_: *mut Env, buffer: Handle) -> Handle { buffer }

unsafe extern "C" {
    fn open(path: *const c_char, flags: i32, ...) -> i32;
    fn write(fd: i32, from: *const u8, size: usize) -> isize;
    fn nanosleep(time: *const [i64; 2], left: Handle) -> i32;
    fn pthread_create(id: *mut usize, attributes: Handle, run: unsafe extern "C" fn(Handle) -> Handle, data: Handle) -> i32;
    fn pthread_join(id: usize, result: Handle) -> i32;
}

pub(super) unsafe fn capture(class: Handle, name: *const c_char, function: Handle) {
    if !diag_class(class) || !equals(class.cast(), CLASS) { return; }
    if equals(name, b"fmodGetInfo\0") { GET_INFO = function; }
    if equals(name, b"fmodProcess\0") { PROCESS = function; }
}
/// Without a player there is no device, and the game runs silently.
pub(super) unsafe fn method(class: Handle, name: *const c_char, sig: *const c_char) -> Option<Handle> {
    if !diag_class(class) || !equals(class.cast(), CLASS) { return None; }
    let method = METHODS.iter().find(|m| equals(name, m.0) && equals(sig, m.1))?;
    // O_RDWR keeps the pipe usable, and writes harmless, if the player ends.
    if PIPE < 0 { PIPE = open(b"/ddb-live/audio\0".as_ptr().cast(), 0o2004002); } // O_CLOEXEC|O_NONBLOCK|O_RDWR
    (PIPE >= 0).then_some(ptr::from_ref(method) as Handle)
}
/// Answer a void call, or report that the method is not one of these.
pub(super) unsafe fn call(method: Handle) -> bool {
    let Some(what) = METHODS.iter().find(|m| ptr::from_ref(*m) as Handle == method).map(|m| m.2) else { return false; };
    if what != Do::Ignore { stop(); }
    if what == Do::Start { start(); }
    true
}

unsafe fn start() {
    if GET_INFO.is_null() || PROCESS.is_null() { return; }
    let table = &mut *ptr::addr_of_mut!(TABLE);
    table.fill(unavailable as Handle);
    table[DIRECT_BUFFER_ADDRESS] = address as Handle;
    ENV = table.as_ptr();
    RUNNING.store(true, Ordering::Release);
    if pthread_create(ptr::addr_of_mut!(THREAD), ptr::null_mut(), run, ptr::null_mut()) != 0 {
        RUNNING.store(false, Ordering::Release);
        THREAD = 0;
        diag_text(b"audio thread not started\0".as_ptr().cast());
    }
}
unsafe fn stop() {
    RUNNING.store(false, Ordering::Release);
    if THREAD != 0 { pthread_join(THREAD, ptr::null_mut()); }
    THREAD = 0;
}
unsafe fn pause() { nanosleep(&[0, 2_000_000], ptr::null_mut()); }

/// Send a whole block. The player takes them at the speed it plays, which sets
/// the pace of the mixer. If it stops taking them, sound is lost instead.
unsafe fn send(block: &[u8]) {
    let (mut done, mut waited) = (0, 0);
    while done < block.len() && RUNNING.load(Ordering::Acquire) {
        let n = write(PIPE, block.as_ptr().add(done), block.len() - done);
        if n > 0 { done += n as usize; waited = 0; continue; }
        // Drop only a block that was not started, so that the next one follows.
        if done == 0 && waited >= 250 { return; }
        waited += 1;
        pause();
    }
}
unsafe extern "C" fn run(_: Handle) -> Handle {
    // The mixer may call the game's own code, which expects an attached thread.
    if threads::enter().is_null() { diag_text(b"audio thread not attached\0".as_ptr().cast()); }
    let env = ptr::addr_of_mut!(ENV) as Handle;
    let info: unsafe extern "system" fn(Handle, Handle, i32) -> i32 = core::mem::transmute(GET_INFO);
    let process: unsafe extern "system" fn(Handle, Handle, Handle) -> i32 = core::mem::transmute(PROCESS);
    let block = &mut *ptr::addr_of_mut!(BLOCK);
    while RUNNING.load(Ordering::Acquire) {
        if info(env, ptr::null_mut(), MIXING) != 1 { pause(); continue; }
        let [rate, channels, frames] = [RATE, CHANNELS, BLOCK_FRAMES].map(|q| info(env, ptr::null_mut(), q).max(0) as usize);
        let bytes = frames.saturating_mul(channels).saturating_mul(2);
        if bytes == 0 || bytes > LONGEST { pause(); continue; }
        block.header = Header { rate: rate as u32, channels: channels as u32, bytes: bytes as u32 };
        process(env, ptr::null_mut(), block.samples.as_mut_ptr().cast());
        send(core::slice::from_raw_parts(ptr::from_ref(&block.header).cast(), size_of::<Header>() + bytes));
    }
    // Let another thread use this attachment.
    threads::leave();
    ptr::null_mut()
}
