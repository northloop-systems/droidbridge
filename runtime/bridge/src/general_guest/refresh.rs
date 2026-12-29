//! Display refresh callbacks. Unity asks Choreographer for them on a thread of
//! its own, waits for them while it renders, and derives the game clock from
//! their times. So they come from a real thread, at 60 Hz of real time.
//!
//! Before that, Unity makes a Java listener from C++ and sends itself a message, to
//! find Choreographer on a thread with a Looper.
use super::{anything, args::Args, arrays, classes, log::note, methods::{self, any, method, Method}, pool, threads, trust, Env, Handle, Native, Registered};
use core::{ffi::{c_char, c_void}, mem::transmute, ptr::{self, null_mut}, sync::atomic::{AtomicBool, AtomicI64, AtomicPtr, AtomicU8, Ordering}};
use ddb_system::{sleep, spawn, uptime};

const PERIOD: i64 = 16_666_667;
/// The callback wants the next refresh.
static WANTED: AtomicBool = AtomicBool::new(false);
static TIME: AtomicI64 = AtomicI64::new(0);
/// JNI table of the refresh thread.
static TABLE: AtomicPtr<Native> = AtomicPtr::new(null_mut());
/// JNIBridge.invoke, and the listener for messages and refreshes.
static INVOKE: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static LISTENER: AtomicI64 = AtomicI64::new(0);

/// How far the setup is.
static STAGE: AtomicU8 = AtomicU8::new(NOTHING);
const NOTHING: u8 = 0;
/// The app lists the interfaces of its listener.
const LISTED: u8 = 1;
/// It handles its message.
const HANDLING: u8 = 2;
const RUNNING: u8 = 3;
fn stage() -> u8 { STAGE.load(Ordering::Acquire) }
pub(super) fn running() -> bool { stage() == RUNNING }
/// Whether references are compared only by address.
pub(super) fn started() -> bool { stage() >= HANDLING }

#[derive(Clone, Copy, PartialEq)]
enum Do { Proxy, Give, Send, Post, Time, Frame, Message, Describe }
static ALWAYS: &[Method<Do>] = &[
    any(c"newInterfaceProxy", Do::Proxy),
    method(c"getInstance", c"()Landroid/view/Choreographer;", Do::Give),
    method(c"doFrame", c"(J)V", Do::Frame),
    method(c"handleMessage", c"(Landroid/os/Message;)Z", Do::Message),
];
static BEFORE: &[Method<Do>] = &[any(c"sendToTarget", Do::Send), any(c"obtainMessage", Do::Give), any(c"getLooper", Do::Give), any(c"<init>", Do::Give)];
static AFTER: &[Method<Do>] = &[
    method(c"postFrameCallback", c"(Landroid/view/Choreographer$FrameCallback;)V", Do::Post),
    method(c"longValue", c"()J", Do::Time),
    method(c"toString", c"()Ljava/lang/String;", Do::Describe),
];
/// The Java side of the listener.
static PROXY: u8 = 0;
/// What it gets: an array with a message, or with the time of the refresh.
static ARGUMENTS: u8 = 1;
static ARGUMENT: u8 = 2;
fn at(object: &'static u8) -> Handle { ptr::from_ref(object) as Handle }
fn what(method: Handle) -> Option<Do> { [ALWAYS, BEFORE, AFTER].iter().find_map(|list| methods::get(list, method)) }
/// These methods also exist as objects, when the listener is called.
pub(super) fn object(h: Handle) -> bool { [&PROXY, &ARGUMENTS, &ARGUMENT].iter().any(|o| at(o) == h) || what(h).is_some() }

pub(super) unsafe fn capture(native: &Registered) {
    if native.is(c"bitter/jnibridge/JNIBridge", c"invoke", c"(JLjava/lang/Class;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;") {
        INVOKE.store(native.function, Ordering::Release);
    }
}
pub(super) unsafe fn method_id(name: *const c_char, signature: *const c_char) -> Option<Handle> {
    let now = match stage() { NOTHING => &[], LISTED => BEFORE, _ => AFTER };
    methods::find(ALWAYS, name, signature).or_else(|| methods::find(now, name, signature))
}
/// Only the list of a listener's interfaces starts the setup. A later array of the
/// same length must not start it again.
pub(super) fn new_array(length: i32, class: Handle) -> Option<Handle> {
    if length != 2 || classes::name(class).is_none() { return None; }
    if stage() == NOTHING && classes::is(class, c"java/lang/Class") { STAGE.store(LISTED, Ordering::Release); }
    Some(at(&ARGUMENTS))
}
pub(super) fn element(array: Handle, index: i32) -> Option<Handle> { (started() && array == at(&ARGUMENTS) && index == 0).then(|| at(&ARGUMENT)) }
pub(super) unsafe fn call(method: Handle, args: Args) -> Option<Handle> {
    match what(method)? {
        Do::Give => Some(anything()),
        Do::Proxy if stage() == LISTED => {
            LISTENER.store(args.get(0), Ordering::Release);
            note("the app has a listener for refreshes");
            Some(at(&PROXY))
        }
        // Unity compares this to recognize the method.
        Do::Describe => pool::intern_bytes(b"public abstract boolean android.os.Handler$Callback.handleMessage(android.os.Message)"),
        _ => None,
    }
}
pub(super) fn call_long(method: Handle) -> Option<i64> { (what(method)? == Do::Time).then(|| TIME.load(Ordering::Acquire)) }
/// Answer a void call, or report that the method is not one of these.
pub(super) unsafe fn call_void(env: *mut Env, method: Handle) -> bool {
    match what(method) {
        Some(Do::Post) => WANTED.store(true, Ordering::Release),
        Some(Do::Send) => if stage() == LISTED && !INVOKE.load(Ordering::Acquire).is_null() && LISTENER.load(Ordering::Acquire) != 0 {
            STAGE.store(HANDLING, Ordering::Release);
            tell(env, c"android/os/Handler$Callback", Do::Message);
            STAGE.store(RUNNING, Ordering::Release);
            start(env);
        },
        Some(_) => {}
        None => return false,
    }
    true
}

/// Call a method of the listener.
unsafe fn tell(env: *mut Env, interface: &core::ffi::CStr, what: Do) {
    let Some(method) = ALWAYS.iter().find(|m| m.does() == what) else { return; };
    type Invoke = unsafe extern "system" fn(*mut Env, Handle, i64, Handle, Handle, Handle) -> Handle;
    transmute::<Handle, Invoke>(INVOKE.load(Ordering::Acquire))(env, at(&PROXY), LISTENER.load(Ordering::Acquire),
        classes::find(interface).unwrap_or(null_mut()), ptr::from_ref(method) as Handle, at(&ARGUMENTS));
}
unsafe fn refreshed(env: *mut Env) {
    WANTED.store(false, Ordering::Release);
    tell(env, c"android/view/Choreographer$FrameCallback", Do::Frame);
}

unsafe extern "system" fn find_class(_: *mut Env, name: *const c_char) -> Handle { classes::find_text(name).unwrap_or(null_mut()) }
unsafe extern "system" fn method_of(_: *mut Env, _: Handle, name: *const c_char, signature: *const c_char) -> Handle { method_id(name, signature).unwrap_or(null_mut()) }
unsafe extern "system" fn element_of(_: *mut Env, array: Handle, index: i32) -> Handle {
    element(array, index).or_else(|| trust::element(array, index)).unwrap_or(null_mut())
}
unsafe extern "system" fn long_of(_: *mut Env, _: Handle, method: Handle, _: Handle) -> i64 { call_long(method).unwrap_or(0) }
unsafe extern "system" fn void_of(env: *mut Env, _: Handle, method: Handle, _: Handle) { call_void(env, method); }
unsafe extern "system" fn same(_: *mut Env, method: Handle) -> Handle { method }
unsafe extern "system" fn keep(_: *mut Env, h: Handle) -> Handle { arrays::retain_global(h); h }
unsafe extern "system" fn instance(_: *mut Env, _: Handle, _: Handle) -> u8 { 1 }

/// Prepare a worker table for the refresh thread. It must outlive the thread.
pub(super) fn install(table: &mut Native) {
    table.find_class = Some(find_class);
    table.from_reflected_method = Some(same);
    table.new_global_ref = Some(keep);
    table.get_method_id = Some(method_of);
    table.is_instance_of = Some(instance);
    table.get_object_array_element = Some(element_of);
    table.call_long_method_v = Some(long_of);
    table.call_void_method_v = Some(void_of);
    TABLE.store(table, Ordering::Release);
}

fn run() {
    // SAFETY: `install` made the table ready before `start` made this thread.
    unsafe { refresh() }
}
unsafe fn refresh() {
    let env = threads::enter();
    let table = TABLE.load(Ordering::Acquire);
    if env.is_null() || table.is_null() { note("refresh thread not attached"); return; }
    (*env).slots = table;
    loop {
        let (now, next) = (uptime(), TIME.load(Ordering::Acquire) + PERIOD);
        if now < next { sleep((next - now).min(PERIOD)); continue; }
        // Skip refreshes that have already passed.
        TIME.store(next + (now - next) / PERIOD * PERIOD, Ordering::Release);
        if WANTED.load(Ordering::Acquire) { refreshed(env); }
    }
}
/// Deliver the first refresh on this thread, then start the clock.
unsafe fn start(env: *mut Env) {
    TIME.store(uptime(), Ordering::Release);
    refreshed(env);
    if spawn(run).is_none() { note("refresh thread not started"); }
}
