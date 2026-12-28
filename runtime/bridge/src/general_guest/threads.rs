//! Explicit owner-thread JNI and one bounded guest pthread attachment lease.
//! A worker obtains a separate restricted Env only after actual HotSpot
//! attachment is acknowledged over the trusted runtime transport.
use super::{abi, Env, Handle, Vm, emit, read_name, g, ptr};
use super::super::{gettid, write};
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
mod admission;
use admission::Admission;

pub(super) const MAX_ATTACH: usize = 64;
static OWNER: AtomicI32 = AtomicI32::new(0);
static MAIN_ENV: AtomicUsize = AtomicUsize::new(0);
static WORKER_ENVS: AtomicUsize = AtomicUsize::new(0);
static VM: AtomicUsize = AtomicUsize::new(0);
static ENABLED: AtomicBool = AtomicBool::new(false);
static ADMISSION: Admission = Admission::new();
static FAILED: AtomicBool = AtomicBool::new(false);
static TICKET: AtomicU32 = AtomicU32::new(0);
static NEXT: AtomicU32 = AtomicU32::new(1);
static VERSION: AtomicI32 = AtomicI32::new(0);
static COMPLETED: AtomicU32 = AtomicU32::new(0);
// Persistent Unity diagnostic only. Preload threads probe java/util/Locale
// and fall back to invariant culture when the class is unavailable.
static PROBE: AtomicBool = AtomicBool::new(false);
static LOCAL: [AtomicI32; MAX_ATTACH] = [const { AtomicI32::new(0) }; MAX_ATTACH];
pub(super) fn enable_probe() { PROBE.store(true, Ordering::Release); }
pub(super) fn probe_enabled() -> bool { PROBE.load(Ordering::Acquire) }
pub(super) unsafe extern "system" fn no_exception(_: *mut Env) -> u8 { 0 }

fn fail(message: &[u8]) {
    if !FAILED.swap(true, Ordering::AcqRel) { unsafe { write(2, message.as_ptr(), message.len()); } }
}
fn tid() -> i32 { unsafe { gettid() } }
fn owner() -> bool { tid() == OWNER.load(Ordering::Acquire) }

pub(super) fn initialize(vm: *mut Vm, main: *mut Env, workers: *mut Env, enabled: bool) {
    OWNER.store(tid(), Ordering::Release);
    MAIN_ENV.store(main as usize, Ordering::Release);
    WORKER_ENVS.store(workers as usize, Ordering::Release);
    VM.store(vm as usize, Ordering::Release);
    ENABLED.store(enabled, Ordering::Release);
}

pub(super) fn owner_env(env: *mut Env) -> bool {
    if owner() && env as usize == MAIN_ENV.load(Ordering::Acquire) { true }
    else { fail(b"DDB JNI owner environment used from wrong thread\n"); false }
}

pub(super) fn failed() -> bool { FAILED.load(Ordering::Acquire) }
pub(super) fn completed() -> u32 { COMPLETED.load(Ordering::Acquire) }

pub(super) fn begin_call(signature: usize) -> bool {
    !failed() && ADMISSION.begin(ENABLED.load(Ordering::Acquire) && (signature < 16 || matches!(signature, 18..=20)))
}
pub(super) fn finish_call() -> bool {
    if !ADMISSION.close() {
        fail(b"DDB JNI worker still attached at native return\n");
    }
    !failed()
}

fn worker_env() -> Option<*mut Env> {
    if PROBE.load(Ordering::Acquire) {
        let id = tid();
        let i = LOCAL.iter().position(|slot| slot.load(Ordering::Acquire) == id)?;
        return Some(unsafe { (WORKER_ENVS.load(Ordering::Acquire) as *mut Env).add(i) });
    }
    let ticket = TICKET.load(Ordering::Acquire) as usize;
    if !(1..=MAX_ATTACH).contains(&ticket) || VERSION.load(Ordering::Acquire) <= 0
        || !ADMISSION.owns(tid()) { return None; }
    let base = WORKER_ENVS.load(Ordering::Acquire) as *mut Env;
    if base.is_null() { return None; }
    Some(unsafe { base.add(ticket-1) })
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

fn number(mut n: u32) -> bool {
    let mut out = [0u8; 10];
    let mut pos = out.len();
    loop {
        pos -= 1; out[pos] = b'0' + (n % 10) as u8; n /= 10;
        if n == 0 { break; }
    }
    emit(&out[pos..])
}

/// Detach a thread that used `enter`.
pub(super) unsafe fn leave() { detach(VM.load(Ordering::Acquire) as *mut Vm); }

fn attach_ack(ticket: u32) -> Option<i32> {
    if !emit(b"THREAD_ATTACH ") || !number(ticket) || !emit(b"\n") { return None; }
    let mut line = [0u8; 80];
    let len = read_name(&mut line)?;
    let mut fields = line[..len].split(|&b| b == b' ');
    if fields.next()? != b"THREAD_ATTACHED" || g::index(fields.next()?)? != ticket as usize { return None; }
    let version = i32::try_from(g::integer(fields.next()?)?).ok()?;
    (fields.next().is_none() && version >= abi::VERSION).then_some(version)
}

pub(super) unsafe extern "system" fn attach(vm: *mut Vm, out: *mut Handle, args: Handle) -> i32 {
    let admission = ADMISSION.snapshot();
    if out.is_null() { return -1; }
    out.write(ptr::null_mut());
    if vm as usize != VM.load(Ordering::Acquire) { return -1; }
    // JavaVMAttachArgs starts with the requested version. Unity passes it with
    // no name or group; both are only hints for a Java thread it won't get.
    if !args.is_null() && (!PROBE.load(Ordering::Acquire)
        || !matches!(args.cast::<i32>().read(), 0x10002 | 0x10004 | abi::VERSION)) { return -1; }
    if owner() { out.write(MAIN_ENV.load(Ordering::Acquire) as Handle); return 0; }
    if let Some(env) = worker_env() { out.write(env.cast()); return 0; }
    if PROBE.load(Ordering::Acquire) {
        let id = tid();
        for (i, slot) in LOCAL.iter().enumerate() {
            if slot.compare_exchange(0, id, Ordering::AcqRel, Ordering::Acquire).is_ok() {
                out.write((WORKER_ENVS.load(Ordering::Acquire) as *mut Env).add(i).cast());
                return 0;
            }
        }
        return -1;
    }
    if !ENABLED.load(Ordering::Acquire) || !ADMISSION.claim(admission, tid()) {
        fail(b"DDB unsupported JNI worker attachment outside admitted primitive call or concurrent lease\n");
        return -1;
    }
    let ticket = NEXT.fetch_add(1, Ordering::AcqRel);
    if ticket == 0 || ticket as usize > MAX_ATTACH {
        fail(b"DDB JNI worker attachment budget exhausted\n"); return -1;
    }
    TICKET.store(ticket, Ordering::Release);
    let Some(version) = attach_ack(ticket) else {
        fail(b"DDB JNI worker host attachment not acknowledged\n"); return -1;
    };
    VERSION.store(version, Ordering::Release);
    let Some(env) = worker_env() else { fail(b"DDB JNI worker environment unavailable\n"); return -1; };
    out.write(env.cast());
    0
}

pub(super) unsafe extern "system" fn detach(vm: *mut Vm) -> i32 {
    if vm as usize != VM.load(Ordering::Acquire) { return -1; }
    if owner() { return -1; } // Java frames remain on the owner stack.
    if worker_env().is_none() { return 0; } // JNI: detaching unattached thread is a no-op.
    if PROBE.load(Ordering::Acquire) {
        let id = tid();
        for (i, slot) in LOCAL.iter().enumerate() {
            if slot.load(Ordering::Acquire) != id { continue; }
            // Release this thread's locals before another thread can take the slot.
            super::workers::detached(i);
            slot.store(0, Ordering::Release);
            return 0;
        }
        return -1;
    }
    let ticket = TICKET.load(Ordering::Acquire);
    let reply = (|| {
        if !emit(b"THREAD_DETACH ") || !number(ticket) || !emit(b"\n") { return None; }
        let mut line = [0u8; 80];
        let len = read_name(&mut line)?;
        let mut fields = line[..len].split(|&b| b == b' ');
        (fields.next()? == b"THREAD_DETACHED" && g::index(fields.next()?)? == ticket as usize
            && fields.next().is_none()).then_some(())
    })();
    if reply.is_none() { fail(b"DDB JNI worker host detachment not acknowledged\n"); return -1; }
    VERSION.store(0, Ordering::Release);
    TICKET.store(0, Ordering::Release);
    COMPLETED.fetch_add(1, Ordering::AcqRel);
    if !ADMISSION.release(tid()) {
        fail(b"DDB JNI worker lease closed before detachment\n"); return -1;
    }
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
    VERSION.load(Ordering::Acquire)
}
