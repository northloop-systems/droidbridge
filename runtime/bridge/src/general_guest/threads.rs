//! Which thread may use which JNI environment. The app's main thread has the full
//! one. Every other thread that attaches itself gets its own, restricted one.
use super::{abi, Env, Handle, Vm, ptr};
use super::super::complain;
use ddb_system::thread;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};

pub(super) const MAX_ATTACH: usize = 64;
static OWNER: AtomicI32 = AtomicI32::new(0);
static MAIN_ENV: AtomicUsize = AtomicUsize::new(0);
static WORKER_ENVS: AtomicUsize = AtomicUsize::new(0);
static VM: AtomicUsize = AtomicUsize::new(0);
static FAILED: AtomicBool = AtomicBool::new(false);
/// The threads that are attached. Their place says which environment they have.
static ATTACHED: [AtomicI32; MAX_ATTACH] = [const { AtomicI32::new(0) }; MAX_ATTACH];
pub(super) unsafe extern "system" fn no_exception(_: *mut Env) -> u8 { 0 }

fn fail(message: &[u8]) {
    if !FAILED.swap(true, Ordering::AcqRel) { complain(message); }
}
fn owner() -> bool { thread() == OWNER.load(Ordering::Acquire) }

pub(super) fn initialize(vm: *mut Vm, main: *mut Env, workers: *mut Env) {
    OWNER.store(thread(), Ordering::Release);
    MAIN_ENV.store(main as usize, Ordering::Release);
    WORKER_ENVS.store(workers as usize, Ordering::Release);
    VM.store(vm as usize, Ordering::Release);
}

pub(super) fn owner_env(env: *mut Env) -> bool {
    if owner() && env as usize == MAIN_ENV.load(Ordering::Acquire) { true }
    else { fail(b"DDB JNI owner environment used from wrong thread\n"); false }
}

pub(super) fn failed() -> bool { FAILED.load(Ordering::Acquire) }

fn worker_env() -> Option<*mut Env> {
    let id = thread();
    let i = ATTACHED.iter().position(|slot| slot.load(Ordering::Acquire) == id)?;
    Some(unsafe { (WORKER_ENVS.load(Ordering::Acquire) as *mut Env).add(i) })
}

/// Position of a worker environment in the attachment table.
pub(super) fn worker_index(env: *mut Env) -> Option<usize> {
    let base = WORKER_ENVS.load(Ordering::Acquire);
    if base == 0 { return None; }
    let index = (env as usize).checked_sub(base)? / core::mem::size_of::<Env>();
    (index < MAX_ATTACH).then_some(index)
}

pub(super) unsafe extern "system" fn get_env(vm: *mut Vm, out: *mut Handle, version: i32) -> i32 {
    if out.is_null() { return -1; }
    out.write(ptr::null_mut());
    if vm as usize != VM.load(Ordering::Acquire) { return -1; }
    if version != abi::VERSION && version != 0x10002 { return -3; }
    if owner() { out.write(MAIN_ENV.load(Ordering::Acquire) as Handle); return 0; }
    match worker_env() {
        Some(env) => { out.write(env.cast()); 0 },
        None => -2,
    }
}

/// Attach the calling thread and return its environment, or null.
pub(super) unsafe fn enter() -> *mut Env {
    let mut env = ptr::null_mut();
    if attach(VM.load(Ordering::Acquire) as *mut Vm, &mut env, ptr::null_mut()) != 0 { return ptr::null_mut(); }
    env.cast()
}

/// Detach a thread that used `enter`.
pub(super) unsafe fn leave() { detach(VM.load(Ordering::Acquire) as *mut Vm); }

pub(super) unsafe extern "system" fn attach(vm: *mut Vm, out: *mut Handle, args: Handle) -> i32 {
    if out.is_null() { return -1; }
    out.write(ptr::null_mut());
    if vm as usize != VM.load(Ordering::Acquire) { return -1; }
    // JavaVMAttachArgs starts with the requested version. Unity passes it with
    // no name or group; both are only hints for a Java thread it won't get.
    if !args.is_null() && !matches!(args.cast::<i32>().read(), 0x10002 | 0x10004 | abi::VERSION) { return -1; }
    if owner() { out.write(MAIN_ENV.load(Ordering::Acquire) as Handle); return 0; }
    if let Some(env) = worker_env() { out.write(env.cast()); return 0; }
    let id = thread();
    for (i, slot) in ATTACHED.iter().enumerate() {
        if slot.compare_exchange(0, id, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            out.write((WORKER_ENVS.load(Ordering::Acquire) as *mut Env).add(i).cast());
            return 0;
        }
    }
    -1
}

pub(super) unsafe extern "system" fn detach(vm: *mut Vm) -> i32 {
    if vm as usize != VM.load(Ordering::Acquire) { return -1; }
    if owner() { return -1; } // Java frames remain on the owner stack.
    let id = thread();
    // JNI: detaching a thread that is not attached does nothing.
    let Some(i) = ATTACHED.iter().position(|slot| slot.load(Ordering::Acquire) == id) else { return 0; };
    // Release this thread's locals before another thread can take the slot.
    super::workers::detached(i);
    ATTACHED[i].store(0, Ordering::Release);
    0
}

pub(super) unsafe extern "system" fn owner_vm(env: *mut Env, out: *mut *mut Vm) -> i32 {
    if out.is_null() || !owner_env(env) { return -1; }
    out.write(VM.load(Ordering::Acquire) as *mut Vm);
    0
}
pub(super) unsafe extern "system" fn worker_vm(env: *mut Env, out: *mut *mut Vm) -> i32 {
    if out.is_null() || worker_env() != Some(env) {
        fail(b"DDB JNI stale or wrong-thread worker environment\n"); return -1;
    }
    out.write(VM.load(Ordering::Acquire) as *mut Vm);
    0
}
pub(super) unsafe extern "system" fn worker_version(env: *mut Env) -> i32 {
    if worker_env() != Some(env) {
        fail(b"DDB JNI stale or wrong-thread worker environment\n"); return -1;
    }
    abi::VERSION
}
