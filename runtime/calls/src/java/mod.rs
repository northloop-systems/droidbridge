//! What `ddb.runtime.Calls` has in Rust, and the threads.
use crate::link::{ask, jni::GET_REGION, Channel, Side, CHANNELS, CHANNELS_AT, FILE, GUEST_ASKS, HOST_ASKS, MAIN};
use std::{cell::Cell, ffi::{c_int, c_void, CString}, process, ptr, slice, sync::{Mutex, OnceLock}, thread};

mod buffers;
mod jni;
mod natives;
mod serve;
mod text;

use jni::{Env, Object, Vm};

extern "C" { fn mmap(address: *mut c_void, size: usize, access: c_int, kind: c_int, file: c_int, at: i64) -> *mut c_void; }
/// Memory of the shared file.
fn map(at: u64, size: usize) -> Option<*mut u8> {
    // SAFETY: The system picks a free place.
    let place = unsafe { mmap(ptr::null_mut(), size, 3, 1, FILE, at as i64) };
    (place.addr() != usize::MAX).then_some(place.cast())
}

/// Nothing sensible can follow.
fn give_up(why: &str) -> ! {
    eprintln!("DDB {why}");
    process::exit(1)
}

/// What stays the same once this has started.
struct Shared {
    channels: &'static [Channel], vm: Vm, class: Object, find: u64, signature: u64, frame: u64, arrays: [Object; 8],
    /// Methods that load a library for this computer, each with the one that loads it for the app.
    loaders: [(u64, u64); 2],
    /// The class that has the second ones.
    loader: Object,
}
impl Shared {
    /// The app gets this method when it looks for that one, as its Java code does (src/launcher/prepare.rs).
    fn method(&self, found: u64) -> u64 { self.loaders.iter().find(|loader| loader.0 == found).map_or(found, |loader| loader.1) }
    /// The class to call this static method with, if the app has it from this one.
    fn owner(&self, class: u64, method: u64) -> u64 { if self.loaders.iter().any(|loader| loader.1 == method) { self.loader.0 } else { class } }
}
// SAFETY: Global references and the numbers of methods can be used in any thread.
unsafe impl Send for Shared {}
// SAFETY: As above.
unsafe impl Sync for Shared {}
static SHARED: OnceLock<Shared> = OnceLock::new();
fn shared() -> &'static Shared { SHARED.get().unwrap_or_else(|| give_up("the app's side is used before it started")) }

/// The channel of a thread. The partner of a thread of Java ends together with it.
struct Mine { channel: Cell<usize>, ends: Cell<bool> }
impl Drop for Mine {
    fn drop(&mut self) { if self.ends.get() { shared().channels[self.channel.get()].end(Side::Host); } }
}
thread_local! { static MINE: Mine = const { Mine { channel: Cell::new(0), ends: Cell::new(false) } }; }
fn enter(channel: usize, ends: bool) { MINE.with(|mine| { mine.channel.set(channel); mine.ends.set(ends); }); }

/// The channel of this thread, with a new partner if it has none.
fn mine() -> &'static Channel {
    let all = shared().channels;
    let known = MINE.with(|mine| mine.channel.get());
    if known != 0 { return &all[known]; }
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock();
    let channel = Channel::take(all, Side::Host).unwrap_or_else(|| give_up("too many threads use the app"));
    let started = all[HOST_ASKS].ask(Side::Host, ask::START, &[channel as u64], &[], &mut |_, _| give_up("the app's side does not start a thread"));
    if started[0] == 0 { give_up("the app's side has no more threads"); }
    enter(channel, true);
    &all[channel]
}
/// Ask the app's side, and do what it wants from Java meanwhile.
fn ask_app(env: Env, what: u32, numbers: &[u64], parts: &[&[u8]]) -> ([u64; 2], &'static Channel) {
    let channel = mine();
    let size = channel.put(parts);
    (ask_app_in_place(env, channel, what, numbers, size), channel)
}
/// As above, with that much in the channel's space already.
fn ask_app_in_place(env: Env, channel: &Channel, what: u32, numbers: &[u64], size: usize) -> [u64; 2] {
    let mut work = serve::Work::new(env);
    channel.ask_in_place(Side::Host, what, numbers, size, &mut |channel, message| work.serve(channel, message))
}

/// Gives each thread of the app that wants to use Java a partner here.
fn attach_all() {
    let shared = shared();
    shared.channels[GUEST_ASKS].serve(Side::Host, &mut |asked, message| {
        if message.what != ask::ATTACH { give_up("the app's side asks for something unknown"); }
        let channel = message.numbers[0] as usize;
        let name = CString::new(asked.payload()).unwrap_or_default();
        let partner = move || {
            let env = shared.vm.attach(&name).unwrap_or_else(|| give_up("Java does not take another thread"));
            enter(channel, false);
            let mut work = serve::Work::new(env);
            shared.channels[channel].serve(Side::Host, &mut |channel, message| work.serve(channel, message));
            shared.vm.detach();
            shared.channels[channel].give_back();
        };
        let started = thread::Builder::new().stack_size(4 << 20).spawn(partner).is_ok();
        asked.answer(Side::Host, [started.into(), 0], &[]);
    });
}

/// The thread that calls this becomes the main one.
#[no_mangle]
extern "system" fn Java_ddb_runtime_Calls_start(env: Env, class: Object) {
    if SHARED.get().is_some() { give_up("the app's side was started twice"); }
    let place = map(CHANNELS_AT, CHANNELS * size_of::<Channel>()).unwrap_or_else(|| give_up("the shared memory is missing"));
    // SAFETY: It is that large, stays, and any bytes are a channel.
    let channels = unsafe { slice::from_raw_parts(place.cast(), CHANNELS) };
    let (system, own) = (env.find_class(c"java/lang/System"), env.find_class(c"ddb/runtime/NativeLoad"));
    let loader = |name| (env.static_method(system, name, c"(Ljava/lang/String;)V"), env.static_method(own, name, c"(Ljava/lang/String;)V"));
    let made = Shared {
        channels, vm: env.vm(), class: env.keep(class),
        find: env.static_method(class, c"find", c"(Ljava/lang/String;)Ljava/lang/Class;"),
        frame: env.static_method(class, c"frame", c"()V"),
        signature: env.static_method(class, c"signature", c"(Ljava/lang/Object;)Ljava/lang/String;"),
        arrays: [c"[Z", c"[B", c"[C", c"[S", c"[I", c"[J", c"[F", c"[D"].map(|name| env.keep(env.find_class(name))),
        loaders: [loader(c"load"), loader(c"loadLibrary")], loader: env.keep(own),
    };
    let _ = SHARED.set(made);
    enter(MAIN, true);
    if thread::Builder::new().name("DDB threads".into()).spawn(attach_all).is_err() { give_up("no thread for the app's side"); }
}

/// Returns why the library could not be loaded, or null. This runs its code.
#[no_mangle]
extern "system" fn Java_ddb_runtime_Calls_load(env: Env, _: Object, path: Object) -> Object {
    let path = text::of(env, path);
    match ask_app(env, ask::LOAD, &[], &[&path, &[0]]) {
        ([0, _], _) => Object::NONE,
        (_, channel) => { let why = channel.payload().to_vec(); text::new(env, &why) }
    }
}
/// The address of the first of these names, each with a zero after it, that a library has, or 0.
#[no_mangle]
extern "system" fn Java_ddb_runtime_Calls_address(env: Env, _: Object, names: Object) -> i64 {
    // Java's own way to write text has no zero in it, so this needs another one.
    let names = String::from_utf16_lossy(&text::units(env, names));
    ask_app(env, ask::FIND, &[], &[names.as_bytes()]).0[0] as i64
}
/// Let the method call what is at this address.
#[no_mangle]
extern "system" fn Java_ddb_runtime_Calls_bind(env: Env, _: Object, class: Object, name: Object, signature: Object, address: i64) -> bool {
    natives::bind(env, class, &text::of(env, name), &text::of(env, signature), address as u64)
}
/// The memory that both see, as one buffer.
#[no_mangle]
extern "system" fn Java_ddb_runtime_Calls_memory(env: Env, _: Object) -> Object { buffers::arena(env) }
/// Where the app sees this buffer: its place in the memory for both, or -1 if it is not there.
#[no_mangle]
extern "system" fn Java_ddb_runtime_Calls_place(env: Env, _: Object, buffer: Object) -> i64 { buffers::in_arena(env, buffer).map_or(-1, |at| at as i64) }
/// A new buffer with this part of the memory for both.
#[no_mangle]
extern "system" fn Java_ddb_runtime_Calls_part(env: Env, _: Object, at: i64, size: i32) -> Object { buffers::of_arena(env, at as u64, size as u64) }

/// Call a function of C with arguments of these kinds.
fn call_c(env: Env, function: i64, result: u8, kinds: Object, values: Object) -> ([u64; 2], &'static Channel) {
    let kinds = text::of(env, kinds);
    let mut all = vec![0u64; kinds.len()];
    // SAFETY: This is the one for long, and there is room for that many. If the array has fewer, Java throws.
    unsafe { env.plain(GET_REGION + 5, [values.0, 0, all.len() as u64, all.as_mut_ptr().expose_provenance() as u64]); }
    let all: Vec<u8> = all.iter().flat_map(|value| value.to_ne_bytes()).collect();
    ask_app(env, ask::CALL_C, &[function as u64, result.into(), kinds.len() as u64], &[&all, &kinds])
}
#[no_mangle]
extern "system" fn Java_ddb_runtime_Calls_c(env: Env, _: Object, function: i64, kinds: Object, values: Object) -> i64 { call_c(env, function, b'J', kinds, values).0[0] as i64 }
/// As above, for a function that gives text, or null.
#[no_mangle]
extern "system" fn Java_ddb_runtime_Calls_text(env: Env, _: Object, function: i64, kinds: Object, values: Object) -> Object {
    match call_c(env, function, b'S', kinds, values) {
        ([0, _], _) => Object::NONE,
        (_, channel) => { let given = channel.payload().to_vec(); text::new(env, &given) }
    }
}
