//! Real HotSpot JNI binding of the admitted multi-class primitive plan.
use super::{abi, Env, Handle, NativeMethod, BOOT_OWNER, INSTALLED_MODE, FINISHED, enter, jni_name, no_exception, read_line, request};
use abi::general::{self as g, Plan, MAX_CLASSES, MAX_PLAN_BYTES};
use std::{cell::RefCell, io::{self, Write}, ptr, sync::atomic::Ordering, thread};

struct Session {
    plan: Plan,
    classes: [Handle; MAX_CLASSES],
    registered: [bool; MAX_CLASSES],
}

thread_local! {
    // Owner-thread only. Global JNI refs are explicitly released in a valid
    // host JNI frame; fatal process exits let HotSpot clean up its own VM.
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

unsafe fn cleanup(env: *mut Env, session: &mut Session) -> Option<()> {
    let table = abi::table(env)?;
    let unregister = table.unregister_natives?;
    let delete = table.delete_global_ref?;
    let mut success = true;
    for owner in 0..session.plan.class_count {
        let class = session.classes[owner];
        if class.is_null() { continue; }
        // UnregisterNatives is not legal under a pending exception.
        if session.registered[owner] {
            if !no_exception(table, env) || unregister(env, class) != 0 { success = false; }
        }
        delete(env, class);
        session.classes[owner] = ptr::null_mut();
    }
    (success && no_exception(table, env)).then_some(())
}

pub(super) unsafe fn release_if_present(env: *mut Env) -> Option<()> {
    SESSION.with(|slot| {
        if let Some(mut session) = slot.borrow_mut().take() { cleanup(env, &mut session) } else { Some(()) }
    })
}

unsafe fn invoke(env: *mut Env, receiver: Handle, id: usize, value: i64) -> i64 {
    let outcome = enter(|| SESSION.with(|slot| {
        if BOOT_OWNER.get() != Some(&thread::current().id()) || FINISHED.load(Ordering::Acquire) || receiver.is_null() {
            return None;
        }
        let session = slot.borrow();
        let session = session.as_ref()?;
        if id >= session.plan.method_count { return None; }
        let method = session.plan.methods[id];
        let class = session.classes[method.owner];
        let table = abi::table(env)?;
        let same = table.is_same_object?;
        if !no_exception(table, env) || !g::input_valid(method.signature, value) { return None; }
        // Static receiver must be the actual declaring jclass. Instance
        // receiver must be a live object of exactly that admitted class.
        // Subclass dispatch is deliberately not implemented in this profile.
        let matches = if method.is_static {
            same(env, receiver, class) != 0
        } else {
            let reference = table.get_object_class?(env, receiver);
            if reference.is_null() { return None; }
            let equal = no_exception(table, env) && same(env, reference, class) != 0;
            table.delete_local_ref?(env, reference);
            equal
        };
        if !matches || !no_exception(table, env) { return None; }
        let mut reader = io::stdin().lock();
        let mut writer = io::stdout().lock();
        request(&mut writer, &format!("JVM_GENERAL_CALL {id} {value}")).ok()?;
        let response = read_line(&mut reader).ok()?;
        let result = response.strip_prefix("GENERAL_RETURN ")?.parse::<i64>().ok()?;
        g::result_valid(method.signature, result).then_some(result)
    }));
    outcome.flatten().unwrap_or_else(|| std::process::abort())
}

// Descriptor-correct static/instance JNI trampolines. Each method has its
// own const ID even when different classes declare the exact same signature.
unsafe extern "system" fn call_nv<const ID: usize>(env: *mut Env, receiver: Handle) {
    let _ = invoke(env, receiver, ID, 0);
}
unsafe extern "system" fn call_ni<const ID: usize>(env: *mut Env, receiver: Handle) -> i32 {
    invoke(env, receiver, ID, 0) as i32
}
unsafe extern "system" fn call_nj<const ID: usize>(env: *mut Env, receiver: Handle) -> i64 {
    invoke(env, receiver, ID, 0)
}
unsafe extern "system" fn call_nz<const ID: usize>(env: *mut Env, receiver: Handle) -> u8 {
    invoke(env, receiver, ID, 0) as u8
}
unsafe extern "system" fn call_iv<const ID: usize>(env: *mut Env, receiver: Handle, value: i32) {
    let _ = invoke(env, receiver, ID, i64::from(value));
}
unsafe extern "system" fn call_ii<const ID: usize>(env: *mut Env, receiver: Handle, value: i32) -> i32 {
    invoke(env, receiver, ID, i64::from(value)) as i32
}
unsafe extern "system" fn call_ij<const ID: usize>(env: *mut Env, receiver: Handle, value: i32) -> i64 {
    invoke(env, receiver, ID, i64::from(value))
}
unsafe extern "system" fn call_iz<const ID: usize>(env: *mut Env, receiver: Handle, value: i32) -> u8 {
    invoke(env, receiver, ID, i64::from(value)) as u8
}
unsafe extern "system" fn call_jv<const ID: usize>(env: *mut Env, receiver: Handle, value: i64) {
    let _ = invoke(env, receiver, ID, value);
}
unsafe extern "system" fn call_ji<const ID: usize>(env: *mut Env, receiver: Handle, value: i64) -> i32 {
    invoke(env, receiver, ID, value) as i32
}
unsafe extern "system" fn call_jj<const ID: usize>(env: *mut Env, receiver: Handle, value: i64) -> i64 {
    invoke(env, receiver, ID, value)
}
unsafe extern "system" fn call_jz<const ID: usize>(env: *mut Env, receiver: Handle, value: i64) -> u8 {
    invoke(env, receiver, ID, value) as u8
}
unsafe extern "system" fn call_zv<const ID: usize>(env: *mut Env, receiver: Handle, value: u8) {
    let _ = invoke(env, receiver, ID, i64::from(value));
}
unsafe extern "system" fn call_zi<const ID: usize>(env: *mut Env, receiver: Handle, value: u8) -> i32 {
    invoke(env, receiver, ID, i64::from(value)) as i32
}
unsafe extern "system" fn call_zj<const ID: usize>(env: *mut Env, receiver: Handle, value: u8) -> i64 {
    invoke(env, receiver, ID, i64::from(value))
}
unsafe extern "system" fn call_zz<const ID: usize>(env: *mut Env, receiver: Handle, value: u8) -> u8 {
    invoke(env, receiver, ID, i64::from(value)) as u8
}

fn trampoline(signature: usize, id: usize) -> Option<Handle> {
    macro_rules! slots {
        ($name:ident) => {{
            let functions = [
                $name::<0> as Handle, $name::<1> as Handle, $name::<2> as Handle, $name::<3> as Handle, $name::<4> as Handle, $name::<5> as Handle, $name::<6> as Handle, $name::<7> as Handle,
                $name::<8> as Handle, $name::<9> as Handle, $name::<10> as Handle, $name::<11> as Handle, $name::<12> as Handle, $name::<13> as Handle, $name::<14> as Handle, $name::<15> as Handle,
                $name::<16> as Handle, $name::<17> as Handle, $name::<18> as Handle, $name::<19> as Handle, $name::<20> as Handle, $name::<21> as Handle, $name::<22> as Handle, $name::<23> as Handle,
                $name::<24> as Handle, $name::<25> as Handle, $name::<26> as Handle, $name::<27> as Handle, $name::<28> as Handle, $name::<29> as Handle, $name::<30> as Handle, $name::<31> as Handle,
                $name::<32> as Handle, $name::<33> as Handle, $name::<34> as Handle, $name::<35> as Handle, $name::<36> as Handle, $name::<37> as Handle, $name::<38> as Handle, $name::<39> as Handle,
                $name::<40> as Handle, $name::<41> as Handle, $name::<42> as Handle, $name::<43> as Handle, $name::<44> as Handle, $name::<45> as Handle, $name::<46> as Handle, $name::<47> as Handle,
                $name::<48> as Handle, $name::<49> as Handle, $name::<50> as Handle, $name::<51> as Handle, $name::<52> as Handle, $name::<53> as Handle, $name::<54> as Handle, $name::<55> as Handle,
                $name::<56> as Handle, $name::<57> as Handle, $name::<58> as Handle, $name::<59> as Handle, $name::<60> as Handle, $name::<61> as Handle, $name::<62> as Handle, $name::<63> as Handle,
                $name::<64> as Handle, $name::<65> as Handle, $name::<66> as Handle, $name::<67> as Handle, $name::<68> as Handle, $name::<69> as Handle, $name::<70> as Handle, $name::<71> as Handle,
                $name::<72> as Handle, $name::<73> as Handle, $name::<74> as Handle, $name::<75> as Handle, $name::<76> as Handle, $name::<77> as Handle, $name::<78> as Handle, $name::<79> as Handle,
                $name::<80> as Handle, $name::<81> as Handle, $name::<82> as Handle, $name::<83> as Handle, $name::<84> as Handle, $name::<85> as Handle, $name::<86> as Handle, $name::<87> as Handle,
                $name::<88> as Handle, $name::<89> as Handle, $name::<90> as Handle, $name::<91> as Handle, $name::<92> as Handle, $name::<93> as Handle, $name::<94> as Handle, $name::<95> as Handle,
                $name::<96> as Handle, $name::<97> as Handle, $name::<98> as Handle, $name::<99> as Handle, $name::<100> as Handle, $name::<101> as Handle, $name::<102> as Handle, $name::<103> as Handle,
                $name::<104> as Handle, $name::<105> as Handle, $name::<106> as Handle, $name::<107> as Handle, $name::<108> as Handle, $name::<109> as Handle, $name::<110> as Handle, $name::<111> as Handle,
                $name::<112> as Handle, $name::<113> as Handle, $name::<114> as Handle, $name::<115> as Handle, $name::<116> as Handle, $name::<117> as Handle, $name::<118> as Handle, $name::<119> as Handle,
                $name::<120> as Handle, $name::<121> as Handle, $name::<122> as Handle, $name::<123> as Handle, $name::<124> as Handle, $name::<125> as Handle, $name::<126> as Handle, $name::<127> as Handle,
            ];
            functions.get(id).copied()
        }};
    }
    match signature {
        0 => slots!(call_nv),
        1 => slots!(call_ni),
        2 => slots!(call_nj),
        3 => slots!(call_nz),
        4 => slots!(call_iv),
        5 => slots!(call_ii),
        6 => slots!(call_ij),
        7 => slots!(call_iz),
        8 => slots!(call_jv),
        9 => slots!(call_ji),
        10 => slots!(call_jj),
        11 => slots!(call_jz),
        12 => slots!(call_zv),
        13 => slots!(call_zi),
        14 => slots!(call_zj),
        15 => slots!(call_zz),
        _ => None,
    }
}

unsafe fn bind(
    env: *mut Env, owners: Handle, declaration_data: Handle,
) -> Option<()> {
    let table = abi::table(env)?;
    if owners.is_null() || !no_exception(table, env) { return None; }
    let data = jni_name(env, table, declaration_data, MAX_PLAN_BYTES as i32)?;
    let bytes = data.as_bytes();
    if !bytes.ends_with(b"\n") { return None; }
    let mut lines = bytes[..bytes.len()-1].split(|&b| b == b'\n');
    let plan = Plan::read(|buf| {
        let line = lines.next()?;
        if line.len() >= buf.len() { return None; }
        buf[..line.len()].copy_from_slice(line);
        Some(line.len())
    })?;
    if lines.next().is_some() || table.get_array_length?(env, owners) != plan.class_count as i32
        || !no_exception(table, env) { return None; }
    let get = table.get_object_array_element?;
    let global = table.new_global_ref?;
    let delete_local = table.delete_local_ref?;
    table.delete_global_ref?;
    table.unregister_natives?;
    let register = table.register_natives?;
    let mut session = Session { plan, classes: [ptr::null_mut(); MAX_CLASSES], registered: [false; MAX_CLASSES] };
    let outcome = (|| {
        for owner in 0..session.plan.class_count {
            let local = get(env, owners, owner as i32);
            if local.is_null() { return None; }
            if !no_exception(table, env) { delete_local(env, local); return None; }
            let class = global(env, local);
            delete_local(env, local);
            if class.is_null() { return None; }
            session.classes[owner] = class;
            if !no_exception(table, env) { return None; }
        }
        let mut reader = io::stdin().lock();
        let mut writer = io::stdout().lock();
        request(&mut writer, "JVM_GENERAL").ok()?;
        writer.write_all(bytes).ok()?;
        writer.flush().ok()?;
        // No HotSpot class is bound until the actual guest JNI_OnLoad
        // succeeded and every admitted native declaration was registered.
        if read_line(&mut reader).ok()?.as_str() != "REGISTER_GENERAL" { return None; }
        for owner in 0..session.plan.class_count {
            let mut entries = Vec::new();
            for (id, method) in session.plan.methods[..session.plan.method_count].iter().enumerate() {
                if method.owner != owner { continue; }
                entries.push(NativeMethod {
                    name: method.name.as_ptr().cast(), signature: g::SIGNATURES[method.signature].as_ptr().cast(),
                    function: trampoline(method.signature, id)?,
                });
            }
            if entries.is_empty() || register(env, session.classes[owner], entries.as_ptr(), entries.len() as i32) != 0 {
                return None;
            }
            session.registered[owner] = true;
            if !no_exception(table, env) { return None; }
        }
        request(&mut writer, "GENERAL_BOUND").ok()?;
        (read_line(&mut reader).ok()?.as_str() == "GENERAL_ACK").then_some(())
    })();
    if outcome.is_none() {
        let _ = cleanup(env, &mut session);
        return None;
    }
    INSTALLED_MODE.set(true).ok()?;
    SESSION.with(|slot| *slot.borrow_mut() = Some(session));
    Some(())
}

#[no_mangle]
pub unsafe extern "system" fn Java_ddb_runtime_NativeBootstrap_bindGeneral(
    env: *mut Env, _class: Handle, owners: Handle, declarations: Handle,
) -> u8 {
    u8::from(enter(|| {
        BOOT_OWNER.set(thread::current().id()).ok()?;
        bind(env, owners, declarations)
    }).flatten().is_some())
}
