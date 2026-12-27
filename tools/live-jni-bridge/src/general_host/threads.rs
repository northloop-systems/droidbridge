//! Real HotSpot Invocation API worker lease. Only the host-side native
//! worker owns its JNIEnv; no VM/JNIEnv address crosses the transport.
use super::{abi, Env, Handle, callbacks};
use abi::Vm;
use std::{ptr, sync::mpsc::{self, Receiver, Sender}, thread::{self, JoinHandle}, time::Duration};

const WAIT: Duration = Duration::from_secs(3);

pub(super) unsafe fn owner_vm(env: *mut Env) -> Option<*mut Vm> {
    let table = abi::table(env)?;
    let mut vm = ptr::null_mut();
    if table.get_java_vm?(env, &mut vm) != 0 || vm.is_null() { return None; }
    let invoke = vm.as_ref()?.slots.as_ref()?;
    let mut actual = ptr::null_mut();
    if invoke.get_env?(vm, &mut actual, abi::VERSION) != 0 || actual != env.cast() { return None; }
    Some(vm)
}

struct Worker {
    ticket: u32,
    control: Sender<()>,
    detached: Receiver<bool>,
    join: Option<JoinHandle<()>>,
}

fn worker_entry(vm_addr: usize, ready: Sender<Option<i32>>, control: Receiver<()>, detached: Sender<bool>) {
    unsafe {
        let vm = vm_addr as *mut Vm;
        let Some(invoke) = vm.as_ref().and_then(|vm| vm.slots.as_ref()) else {
            let _ = ready.send(None); return;
        };
        let (Some(get), Some(attach), Some(detach)) = (invoke.get_env, invoke.attach_current_thread, invoke.detach_current_thread) else {
            let _ = ready.send(None); return;
        };
        let mut before: Handle = ptr::null_mut();
        if get(vm, &mut before, abi::VERSION) != -2 || !before.is_null() {
            let _ = ready.send(None); return;
        }
        let mut local = ptr::null_mut();
        if attach(vm, &mut local, ptr::null_mut()) != 0 {
            let _ = ready.send(None); return;
        }
        let version = (|| {
            if local.is_null() { return None; }
            let mut attached = ptr::null_mut();
            if get(vm, &mut attached, abi::VERSION) != 0 || attached != local { return None; }
            let env: *mut Env = local.cast();
            let table = abi::table(env)?;
            let mut same_vm = ptr::null_mut();
            if table.get_java_vm?(env, &mut same_vm) != 0 || same_vm != vm { return None; }
            let version = table.get_version?(env);
            (version >= abi::VERSION).then_some(version)
        })();
        if version.is_some() && ready.send(version).is_ok() {
            let _ = control.recv();
        } else if version.is_none() {
            let _ = ready.send(None);
        }
        // This must occur on the very same native host thread that attached.
        let detached_ok = detach(vm) == 0;
        let mut after = ptr::null_mut();
        let detached_ok = detached_ok && get(vm, &mut after, abi::VERSION) == -2 && after.is_null();
        let _ = detached.send(detached_ok);
    }
}

impl Worker {
    fn start(vm: *mut Vm, ticket: u32) -> Option<(Self, i32)> {
        let (ready_tx, ready_rx) = mpsc::channel();
        let (control_tx, control_rx) = mpsc::channel();
        let (detached_tx, detached_rx) = mpsc::channel();
        let address = vm as usize;
        let join = thread::Builder::new().name("ddb-jni-worker".into()).spawn(move ||
            worker_entry(address, ready_tx, control_rx, detached_tx)
        ).ok()?;
        let worker = Self { ticket, control: control_tx, detached: detached_rx, join: Some(join) };
        let version = ready_rx.recv_timeout(WAIT).ok()??;
        eprintln!("DDB attached real HotSpot native worker thread");
        Some((worker, version))
    }

    fn stop(&mut self) -> bool {
        let Some(join) = self.join.take() else { return false; };
        let _ = self.control.send(());
        let acknowledged = self.detached.recv_timeout(WAIT) == Ok(true);
        acknowledged && join.join().is_ok()
    }

    fn finish(mut self) -> Option<()> {
        if !self.stop() { return None; }
        eprintln!("DDB detached real HotSpot native worker thread (GetEnv detached)");
        Some(())
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if self.join.is_some() && self.stop() {
            eprintln!("DDB cleaned abandoned HotSpot native worker thread");
        }
    }
}

/// Primitive native callback is synchronously awaiting its guest result;
/// only this narrow worker control protocol may interleave. An unjoined
/// worker on any failure is detached via the lease guard.
pub(super) fn scalar_reply(
    vm: *mut Vm, signature: usize, receiver: Option<(*mut Env, Handle, Handle)>, reader: &mut impl std::io::BufRead, writer: &mut impl std::io::Write,
) -> Option<String> {
    let mut worker: Option<Worker> = None;
    let mut last = 0u32;
    let mut callback = callbacks::Callbacks::new();
    for _ in 0..=128 {
        let line = super::read_line(reader).ok()?;
        if line.starts_with("GENERAL_RETURN ") {
            return worker.is_none().then_some(line);
        }
        if !abi::general::primitive_signature(signature) { return None; }
        if line.starts_with("CALLBACK_") {
            if worker.is_some() || last != 0 { return None; }
            let (env, owner, actual) = receiver?;
            unsafe { callback.handle(env, owner, actual, line.as_bytes(), writer)?; }
            continue;
        }
        let fields: Vec<_> = line.split(' ').collect();
        let [kind, ticket] = fields.as_slice() else { return None; };
        let ticket = ticket.parse::<u32>().ok().filter(|&n| (1..=64).contains(&n))?;
        match *kind {
            "JVM_THREAD_ATTACH" if worker.is_none() && ticket > last => {
                let (lease, version) = Worker::start(vm, ticket)?;
                worker = Some(lease);
                last = ticket;
                super::request(writer, &format!("JVM_THREAD_ATTACHED {ticket} {version}")).ok()?;
            },
            "JVM_THREAD_DETACH" if worker.as_ref().is_some_and(|lease| lease.ticket == ticket) => {
                worker.take()?.finish()?;
                super::request(writer, &format!("JVM_THREAD_DETACHED {ticket}")).ok()?;
            },
            _ => return None,
        }
    }
    None
}
