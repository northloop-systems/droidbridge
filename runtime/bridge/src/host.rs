//! The Java side of the bridge: a library that Java loads. It binds the native methods
//! of the app's classes and sends each call to the supervisor, over standard output.
use ddb_fixture_jni::{self as abi, Env, Handle};
use std::{cell::Cell, io, sync::{atomic::{AtomicBool, Ordering}, OnceLock}, thread::{self, ThreadId}};

mod general_host;
use general_host::{jni::Jni, wire};

static FINISHED: AtomicBool = AtomicBool::new(false);
/// The thread that began the session, which is the only one that may use it.
static OWNER: OnceLock<ThreadId> = OnceLock::new();
thread_local! { static ACTIVE: Cell<bool> = const { Cell::new(false) }; }

fn owns_session() -> bool { OWNER.get() == Some(&thread::current().id()) && !FINISHED.load(Ordering::Acquire) }

/// Does something with Java, unless this thread is in the middle of that already.
///
/// # Safety
/// The environment must be the one that Java gave to the native method that runs.
unsafe fn enter<T>(env: *mut Env, act: impl for<'j> FnOnce(Jni<'j>) -> Option<T>) -> Option<T> {
    struct Leave;
    impl Drop for Leave { fn drop(&mut self) { ACTIVE.set(false); } }
    if ACTIVE.replace(true) { return None; }
    let _leave = Leave;
    act(Jni::new(env)?)
}

/// # Safety
/// Only Java may call this, for `NativeBootstrap.bindGeneral(Class[], String)`.
#[no_mangle]
pub unsafe extern "system" fn Java_ddb_runtime_NativeBootstrap_bindGeneral(env: *mut Env, _class: Handle, classes: Handle, declarations: Handle) -> u8 {
    u8::from(enter(env, |jni| {
        OWNER.set(thread::current().id()).ok()?;
        general_host::bind(jni, &jni.object(classes)?, &jni.object(declarations)?)
    }).is_some())
}

/// The app is done. The supervisor confirms that its ARM64 side ended well.
///
/// # Safety
/// Only Java may call this, for `NativeBootstrap.completeInstalled()`.
#[no_mangle]
pub unsafe extern "system" fn Java_ddb_runtime_NativeBootstrap_completeInstalled(env: *mut Env, _class: Handle) -> u8 {
    u8::from(enter(env, |jni| {
        if !owns_session() { return None; }
        FINISHED.store(true, Ordering::Release);
        general_host::release(jni)?;
        wire::say(&mut io::stdout().lock(), "JVM_DONE\n")?;
        wire::hears(&mut io::stdin().lock(), "INSTALLED_ACK")
    }).is_some())
}
