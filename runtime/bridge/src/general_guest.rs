//! Starts the app's library and answers it while the Java side calls its methods.
//! No address of either side goes to the other one.
use super::{abi::{self, general::{self as g, Plan, MAX_CLASSES, MAX_METHODS}}, complain, read_name, Env, Handle, Invoke, Native, OnLoadFn, Vm};
use core::{mem::transmute, ptr::{self, null_mut, NonNull}, sync::atomic::{AtomicBool, Ordering}};
use ddb_system::{exists, Library};

mod app;
mod args;
mod arrays;
mod audio;
mod classes;
mod clipboard;
mod device;
mod eos;
mod input;
mod inspect;
mod java;
mod keychain;
mod log;
mod methods;
mod natives;
mod objects;
mod packs;
mod patch;
mod play;
mod pool;
mod references;
mod reflection;
mod refresh;
mod session;
mod softinput;
mod strings;
mod threads;
mod trust;
mod wire;
mod workers;
use natives::Registered;

/// What the app's main thread works with. The app has the address of the first
/// field, and gives it with every call.
#[repr(C)]
struct State {
    prefix: Env,
    plan: Plan,
    /// The app's function for each method of the plan, or null.
    native: [Handle; MAX_METHODS],
    /// The classes of the plan during JNI_OnLoad, and which the app has.
    class_tokens: [u8; MAX_CLASSES],
    startup_live: [bool; MAX_CLASSES],
    /// JNI_OnLoad is done.
    ready: bool,
    /// The app did something that the bridge cannot answer.
    failed: bool,
    // What follows belongs to one call.
    active_method: Option<usize>,
    packet: g::Call,
    references: references::References,
    texts: [strings::Text; 3],
    second: g::SecondString,
    /// How the app made the string that it returns.
    made: Option<usize>,
    arrays: arrays::Arrays,
    reflection: reflection::Scope,
}
impl State {
    fn new(functions: &Native, plan: Plan) -> Self {
        Self {
            prefix: Env { slots: functions }, plan, native: [null_mut(); MAX_METHODS], class_tokens: [0; MAX_CLASSES], startup_live: [false; MAX_CLASSES],
            ready: false, failed: false, active_method: None, packet: g::Call::primitives([0; 3]), references: references::References::new(),
            texts: [const { strings::Text::new() }; 3], second: g::SecondString::absent(), made: None, arrays: arrays::Arrays::new(), reflection: reflection::Scope::new(),
        }
    }
    /// The session ends with the current call.
    fn refuse(&mut self, why: &str) {
        // The first reason is the one that counts.
        if !core::mem::replace(&mut self.failed, true) { complain("The bridge cannot answer the app:"); complain(why); }
    }
}
unsafe fn owner_state<'a>(env: *mut Env) -> Option<&'a mut State> {
    threads::owner_env(env).then(|| &mut *env.cast::<State>())
}

/// There is a window, so the session has no end of its own.
static LIVE: AtomicBool = AtomicBool::new(false);
fn live() -> bool { LIVE.load(Ordering::Relaxed) }

/// An object that never expires, or none.
#[derive(Clone, Copy)]
struct Kept(Handle);
// SAFETY: What it points at never changes.
unsafe impl Send for Kept {}
// SAFETY: As above.
unsafe impl Sync for Kept {}
impl Kept { const NONE: Self = Self(null_mut()); }

/// An object where the app only needs that there is one.
fn anything() -> Handle {
    static ANYTHING: u8 = 0;
    ptr::from_ref(&ANYTHING).cast_mut().cast()
}

/// Why the program ends, for the Java side.
const BAD_PLAN: i32 = 20;
const NO_LIBRARY: i32 = 21;
const NO_ENTRY: i32 = 22;
const BAD_ENTRY: i32 = 23;
const NOT_STARTED: i32 = 24;
const BAD_CALL: i32 = 25;
const NO_APP: i32 = 29;

pub(super) fn run() -> i32 {
    let Some(plan) = Plan::read(read_name) else { return BAD_PLAN; };
    // SAFETY: The launcher put its own libraries there.
    let services = match unsafe { session::Services::open() } { Ok(services) => services, Err(code) => return code };
    if !app::load() { return NO_APP; }
    LIVE.store(exists(c"/ddb-live/gl"), Ordering::Relaxed);
    // Unity's network thread asks java.net.ProxySelector for a proxy unless
    // this is set. Workers have no Java objects here, and an unchecked null
    // byte[] crashes them. An empty value selects a direct connection.
    // SAFETY: The app has not started, so there are no other threads.
    if !unsafe { ddb_system::default_variable(c"UNITY_PROXYSERVER", c"") } { return BAD_PLAN; }

    let (mut functions, mut worker_functions, mut refresh_functions) = (Native::empty(), Native::empty(), Native::empty());
    objects::install(&mut functions);
    workers::install(&mut worker_functions);
    workers::install(&mut refresh_functions);
    refresh::install(&mut refresh_functions);
    // Each thread has an address of its own, so that it cannot use another's.
    let mut worker_envs: [Env; threads::MAX_ATTACH] = core::array::from_fn(|_| Env { slots: &worker_functions });
    let mut state = State::new(&functions, plan);
    let env = ptr::from_mut(&mut state).cast::<Env>();
    let invoke = Invoke { reserved: [null_mut(); 3], destroy_vm: None, attach_current_thread: Some(threads::attach),
        detach_current_thread: Some(threads::detach), get_env: Some(threads::get_env), attach_current_thread_as_daemon: None };
    let mut vm = Vm { slots: &invoke };
    let vm = ptr::from_mut(&mut vm);
    threads::initialize(vm, env, worker_envs.as_mut_ptr());
    // SAFETY: All of this lives until the program ends.
    match unsafe { host(vm, env, &services) } { Ok(()) => 0, Err(code) => code }
}
unsafe fn host(vm: *mut Vm, env: *mut Env, services: &session::Services) -> Result<(), i32> {
    let library = Library::open(c"/fixture/libddb_admitted_module.so").ok_or(NO_LIBRARY)?;
    let start = library.symbol(c"JNI_OnLoad").ok_or(NO_ENTRY)?;
    let version = transmute::<NonNull<_>, OnLoadFn>(start)(vm, null_mut());
    if version != abi::VERSION { complain("The app wants another version of JNI"); return Err(BAD_ENTRY); }
    let state = owner_state(env).ok_or(BAD_ENTRY)?;
    if state.failed || threads::failed() || !natives::complete(state) { return Err(BAD_ENTRY); }
    state.ready = true;
    eos::start(vm);
    let mut reply = [0; 16];
    if !wire::say(format_args!("GENERAL_READY")) || wire::line(&mut reply) != Some(b"START") { return Err(NOT_STARTED); }
    session::run(env, services).ok_or(BAD_CALL)
}
