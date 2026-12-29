//! Which channel a thread has, and with it a JNI environment.
use super::{ask_starter, bytes, channels, env, give_up, serve};
use crate::link::{ask, Channel, Side};
use core::{ffi::{c_char, c_void}, ptr};
use ddb_system::Local;

/// The functions of JavaVM.
#[repr(C)]
#[allow(dead_code)] // The app reads it.
struct Functions([*const c_void; 8]);
// SAFETY: As above.
unsafe impl Sync for Functions {}
static FUNCTIONS: Functions = Functions([ptr::null(), ptr::null(), ptr::null(), destroy as *const c_void, attach as *const c_void, detach as *const c_void, get as *const c_void, attach as *const c_void]);
#[repr(C)]
struct Vm(*const Functions);
// SAFETY: As above.
unsafe impl Sync for Vm {}
static VM: Vm = Vm(&FUNCTIONS);
pub fn vm() -> *const c_void { ptr::from_ref(&VM).cast() }

const DETACHED: i32 = -2;

/// The number of the channel, or 0. No thread has channel 0 for this.
static MINE: Local = Local::new(gone);
/// An attached thread ended without detaching itself.
extern "C" fn gone(channel: *mut c_void) { leave(channel.addr()); }
fn leave(channel: usize) { channels()[channel].end(Side::Guest); }

pub fn enter(channel: usize) { if !MINE.set(channel) { give_up(format_args!("DDB no room for a thread")); } }
pub fn forget() { let _ = MINE.set(0); }
fn env() -> Option<*const c_void> {
    (MINE.get() != 0).then(env::pointer)
}
/// Ask the thread's partner.
pub fn ask(what: u32, numbers: &[u64], parts: &[&[u8]]) -> ([u64; 2], &'static Channel) {
    let channel = MINE.get();
    if channel == 0 { give_up(format_args!("DDB the app uses JNI in a thread that is not attached")); }
    let channel = &channels()[channel];
    (channel.ask(Side::Guest, what, numbers, parts, &mut serve), channel)
}

extern "system" fn destroy(_: *const c_void) -> i32 { -1 }
/// # Safety
/// There is room for the answer.
unsafe extern "system" fn get(_: *const c_void, out: *mut *const c_void, _version: i32) -> i32 {
    // SAFETY: The caller promises this.
    unsafe { out.write(env().unwrap_or(ptr::null())); }
    if env().is_some() { 0 } else { DETACHED }
}
#[repr(C)]
struct Wanted { version: i32, name: *const c_char, group: *const c_void }
/// # Safety
/// There is room for the answer, and `wanted` is null or as JNI says.
unsafe extern "system" fn attach(_: *const c_void, out: *mut *const c_void, wanted: *const Wanted) -> i32 {
    if env().is_none() {
        // SAFETY: The caller promises this.
        let name = unsafe { wanted.as_ref().map_or(&[][..], |wanted| bytes(wanted.name)) };
        let Some(channel) = Channel::take(channels(), Side::Guest) else { return -1; };
        if ask_starter(ask::ATTACH, &[channel as u64], &[&name[..name.len().min(100)]])[0] == 0 {
            channels()[channel].give_back();
            return -1;
        }
        enter(channel);
    }
    // SAFETY: The caller promises this.
    unsafe { out.write(env().unwrap_or(ptr::null())); }
    0
}
extern "system" fn detach(_: *const c_void) -> i32 {
    let channel = MINE.get();
    if channel != 0 {
        forget();
        leave(channel);
    }
    0
}
