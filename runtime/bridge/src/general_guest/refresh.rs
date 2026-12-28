//! Display refresh callbacks. Unity asks Choreographer for them on a thread of
//! its own, waits for them while it renders, and derives the game clock from
//! their times. So they come from a real thread, at 60 Hz of real time.
use super::{arrays, diag_text, equals, input, tag, threads, trust, Env, Handle, Native,
    DIAG_CLASSES, INVOKE, LONG_VALUE, POST_FRAME, PROXY};
use core::{ffi::c_char, ptr, sync::atomic::{AtomicBool, AtomicI64, Ordering}};

const PERIOD: i64 = 16_666_667;
/// The callback wants the next refresh.
static WANTED: AtomicBool = AtomicBool::new(false);
static TIME: AtomicI64 = AtomicI64::new(0);
/// JNI table of the refresh thread.
static mut TABLE: *const Native = ptr::null();

pub(super) fn request() { WANTED.store(true, Ordering::Release); }
/// Time of the current refresh, in nanoseconds.
pub(super) fn time() -> i64 { TIME.load(Ordering::Acquire) }

unsafe fn dispatch(env: *mut Env) {
    WANTED.store(false, Ordering::Release);
    let invoke: unsafe extern "system" fn(*mut Env, Handle, i64, Handle, Handle, Handle) -> Handle = core::mem::transmute(INVOKE);
    invoke(env, tag(0), PROXY, find_class(env, b"android/view/Choreographer$FrameCallback\0".as_ptr().cast()), tag(5), tag(3));
}

unsafe extern "system" fn find_class(_: *mut Env, name: *const c_char) -> Handle {
    DIAG_CLASSES.iter().find(|n| equals(name, n)).map_or(ptr::null_mut(), |n| n.as_ptr() as Handle)
}
unsafe extern "system" fn method_id(_: *mut Env, _: Handle, name: *const c_char, sig: *const c_char) -> Handle {
    if equals(name, b"doFrame\0") && equals(sig, b"(J)V\0") { return tag(5); }
    if equals(name, b"longValue\0") && equals(sig, b"()J\0") { return ptr::addr_of!(LONG_VALUE) as Handle; }
    if equals(name, b"postFrameCallback\0") { return ptr::addr_of!(POST_FRAME) as Handle; }
    ptr::null_mut()
}
/// The only array this thread sees holds doFrame's boxed time.
unsafe extern "system" fn element(_: *mut Env, array: Handle, index: i32) -> Handle {
    if array == tag(3) && index == 0 { tag(4) } else { trust::element(array, index).unwrap_or(ptr::null_mut()) }
}
unsafe extern "system" fn call_long(_: *mut Env, _: Handle, method: Handle, _: Handle) -> i64 {
    if method == ptr::addr_of!(LONG_VALUE) as Handle { time() } else { 0 }
}
unsafe extern "system" fn call_void(_: *mut Env, _: Handle, method: Handle, _: Handle) {
    if method == ptr::addr_of!(POST_FRAME) as Handle { request(); }
}
unsafe extern "system" fn reflected(_: *mut Env, method: Handle) -> Handle { method }
unsafe extern "system" fn keep(_: *mut Env, h: Handle) -> Handle { arrays::retain_global(h); h }
unsafe extern "system" fn instance(_: *mut Env, _: Handle, _: Handle) -> u8 { 1 }

/// Prepare a worker table for the refresh thread. It must outlive the thread.
pub(super) unsafe fn install(table: &mut Native) {
    table.find_class = Some(find_class);
    table.slots7_20[7 - 7] = reflected as Handle;
    table.new_global_ref = Some(keep);
    table.get_method_id = Some(method_id);
    table.is_instance_of = Some(instance);
    table.get_object_array_element = Some(element);
    table.slots52_53[1] = call_long as Handle;
    table.slots55_62[62 - 55] = call_void as Handle;
    TABLE = ptr::from_ref(table);
}

unsafe extern "C" fn run(_: Handle) -> Handle {
    unsafe extern "C" { fn nanosleep(time: *const [i64; 2], left: Handle) -> i32; }
    let env = threads::enter();
    if env.is_null() || TABLE.is_null() { diag_text(b"refresh thread not attached\0".as_ptr().cast()); return ptr::null_mut(); }
    (*env).slots = TABLE;
    loop {
        let (now, next) = (input::uptime(), time() + PERIOD);
        if now < next { nanosleep(&[0, (next - now).min(PERIOD)], ptr::null_mut()); continue; }
        // Skip refreshes that have already passed.
        TIME.store(next + (now - next) / PERIOD * PERIOD, Ordering::Release);
        if WANTED.load(Ordering::Acquire) { dispatch(env); }
    }
}
/// Deliver the first refresh on this thread, then start the clock.
pub(super) unsafe fn start(env: *mut Env) {
    unsafe extern "C" { fn pthread_create(id: *mut usize, attributes: Handle, run: unsafe extern "C" fn(Handle) -> Handle, data: Handle) -> i32; }
    TIME.store(input::uptime(), Ordering::Release);
    dispatch(env);
    let mut id = 0;
    if pthread_create(&mut id, ptr::null_mut(), run, ptr::null_mut()) != 0 {
        diag_text(b"refresh thread not started\0".as_ptr().cast());
    }
}
