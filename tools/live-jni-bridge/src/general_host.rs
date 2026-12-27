//! Real HotSpot JNI binding of the admitted multi-class primitive plan.
use super::{abi, Env, Handle, NativeMethod, LocalRef, BOOT_OWNER, INSTALLED_MODE, FINISHED, enter, jni_name, no_exception, read_line, request};
use abi::general::{self as g, Plan, MAX_CLASSES, MAX_PLAN_BYTES};
use std::{cell::RefCell, io::{self, Write}, ptr, sync::atomic::Ordering, thread};

mod arrays;
mod object_arrays;
mod strings;
mod threads;
mod callbacks;
mod context;
enum Outcome { Scalar(i64), Reference(Handle) }

struct Session {
    plan: Plan,
    vm: *mut abi::Vm,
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

/// Copy actual JNI-managed representations into a bounded owned transport
/// buffer, releasing the JVM's borrowed pointers inside this native call.
unsafe fn string_data(env: *mut Env, reference: Handle) -> Option<(Vec<u16>, Vec<u8>)> {
    let table = abi::table(env)?;
    let actual = table.get_object_class?(env, reference);
    if actual.is_null() { return None; }
    let actual = LocalRef { table, env, reference: actual };
    let expected = table.find_class?(env, b"java/lang/String\0".as_ptr().cast());
    if expected.is_null() { return None; }
    let expected = LocalRef { table, env, reference: expected };
    if !no_exception(table, env) || table.is_same_object?(env, actual.reference, expected.reference) == 0 {
        return None;
    }
    let length = usize::try_from(table.get_string_length?(env, reference)).ok()?;
    if length > g::MAX_UTF16 || !no_exception(table, env) { return None; }
    let release = table.release_string_chars?;
    let units = table.get_string_chars?(env, reference, ptr::null_mut());
    if units.is_null() { return None; }
    let utf16 = std::slice::from_raw_parts(units, length).to_vec();
    release(env, reference, units);
    if !no_exception(table, env) { return None; }
    let length = usize::try_from(table.get_string_utf_length?(env, reference)).ok()?;
    if length > g::MAX_UTF8 || !no_exception(table, env) { return None; }
    let release = table.release_string_utf_chars?;
    let bytes = table.get_string_utf_chars?(env, reference, ptr::null_mut());
    if bytes.is_null() { return None; }
    let utf8 = std::slice::from_raw_parts(bytes.cast::<u8>(), length).to_vec();
    release(env, reference, bytes);
    if utf8.contains(&0) || !no_exception(table, env) { return None; }
    Some((utf16, utf8))
}

/// Read the actual final managed Surface object, not app-supplied size or
/// generation integers. Geometry is a coherent one-shot runtime snapshot.
unsafe fn surface_snapshot(env: *mut Env, reference: Handle) -> Option<[i64; 3]> {
    if reference.is_null() { return None; }
    let table = abi::table(env)?;
    let actual = table.get_object_class?(env, reference);
    if actual.is_null() { return None; }
    let actual = LocalRef { table, env, reference: actual };
    let expected = table.find_class?(env, b"android/view/Surface\0".as_ptr().cast());
    if expected.is_null() { return None; }
    let expected = LocalRef { table, env, reference: expected };
    if !no_exception(table, env) || table.is_same_object?(env, actual.reference, expected.reference) == 0 {
        return None;
    }
    let method = table.get_method_id?(env, expected.reference, b"ddbGeometrySnapshot\0".as_ptr().cast(), b"()J\0".as_ptr().cast());
    if method.is_null() || !no_exception(table, env) { return None; }
    let packed = table.call_long_method_a?(env, reference, method, ptr::null());
    if !no_exception(table, env) || packed <= 0 { return None; }
    let (generation, width, height) = (packed >> 16, (packed >> 8) & 255, packed & 255);
    if !(1..=i32::MAX as i64).contains(&generation) || !(1..=128).contains(&width) || !(1..=128).contains(&height) {
        return None;
    }
    Some([generation, width, height])
}

/// AssetManager identity is the trusted current package owner, not merely
/// an instance of the right public class or an app-constructed backend.
unsafe fn admitted_asset_manager(env: *mut Env, reference: Handle) -> Option<()> {
    if reference.is_null() { return None; }
    let table = abi::table(env)?;
    let actual = table.get_object_class?(env, reference);
    if actual.is_null() { return None; }
    let actual = LocalRef { table, env, reference: actual };
    let expected = table.find_class?(env, b"android/content/res/AssetManager\0".as_ptr().cast());
    if expected.is_null() { return None; }
    let expected = LocalRef { table, env, reference: expected };
    if !no_exception(table, env) || table.is_same_object?(env, actual.reference, expected.reference) == 0 {
        return None;
    }
    let runtime = table.find_class?(env, b"ddb/runtime/ManagedProcess\0".as_ptr().cast());
    if runtime.is_null() { return None; }
    let runtime = LocalRef { table, env, reference: runtime };
    if !no_exception(table, env) { return None; }
    let method = table.get_static_method_id?(env, runtime.reference, b"ddbIsCurrentAssetManager\0".as_ptr().cast(),
        b"(Landroid/content/res/AssetManager;)Z\0".as_ptr().cast());
    if method.is_null() || !no_exception(table, env) { return None; }
    #[repr(C)]
    union JValue { object: Handle, long: i64 }
    let argument = JValue { object: reference };
    let admitted = table.call_static_boolean_method_a?(env, runtime.reference, method, ptr::addr_of!(argument).cast());
    (admitted == 1 && no_exception(table, env)).then_some(())
}

unsafe fn invoke_any(env: *mut Env, receiver: Handle, id: usize, args: [i64; 3], reference: Option<Handle>, second: Option<Handle>, multi: Option<[Handle; 3]>) -> Outcome {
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
        if !no_exception(table, env) { return None; }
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
        let mut packet = g::Call::primitives(args);
        let count = g::multi_arity(method.signature);
        let mut string = None;
        if let Some(values) = multi {
            if count == 0 || reference.is_some() || second.is_some()
                || values[count..].iter().any(|value| !value.is_null()) { return None; }
            for i in 0..count {
                let value = values[i];
                if value.is_null() { packet.args[i] = -1; continue; }
                if method.argument_class(i) == g::STRING_CLASS {
                    let data = string_data(env, value)?;
                    packet.utf16 = data.0.len();
                    packet.utf8 = data.1.len();
                    string = Some(data);
                    packet.args[i] = (i + 1) as i64;
                    continue;
                }
                let actual = table.get_object_class?(env, value);
                if actual.is_null() { return None; }
                let actual = LocalRef { table, env, reference: actual };
                let expected = session.classes[method.argument_class(i)];
                if !no_exception(table, env) || same(env, actual.reference, expected) == 0 {
                    eprintln!("DDB unsupported JNI object argument: class is outside admitted declarations");
                    return None;
                }
                packet.args[i] = if !method.is_static && same(env, receiver, value) != 0 { 0 }
                    else if let Some(previous) = values[..i].iter().position(|&prior| !prior.is_null() && same(env, prior, value) != 0) {
                        packet.args[previous]
                    } else { (i + 1) as i64 };
            }
        } else if count != 0 { return None; }
        let mut array = None;
        let mut object_array = None;
        if let Some(reference) = reference {
            match method.signature {
                16 | 17 | 31 | 32 | 33 | 34 => if reference.is_null() { packet.kind = g::REF_NULL; } else {
                    let Some(data) = string_data(env, reference) else {
                        eprintln!("DDB unsupported JNI String argument: exceeds bounds or actual JNI conversion failed");
                        return None;
                    };
                    packet.kind = g::REF_STRING;
                    packet.utf16 = data.0.len();
                    packet.utf8 = data.1.len();
                    string = Some(data);
                },
                21 | g::APP_REF_VOID | g::APP_REF_BOOL => if reference.is_null() { packet.kind = g::REF_NULL; } else {
                    let actual = table.get_object_class?(env, reference);
                    if actual.is_null() { return None; }
                    let actual = LocalRef { table, env, reference: actual };
                    if !no_exception(table, env) { return None; }
                    let declared = method.reference_class;
                    let Some(owner) = (0..session.plan.class_count)
                        .filter(|&owner| if declared != g::NO_OWNER { owner == declared }
                            else { session.registered[owner] })
                        .find(|&owner| same(env, actual.reference, session.classes[owner]) != 0) else {
                        eprintln!("DDB unsupported JNI object argument: class is outside admitted declarations");
                        return None;
                    };
                    packet.owner = owner;
                    packet.kind = g::REF_OBJECT;
                    packet.alias = !method.is_static && same(env, receiver, reference) != 0;
                },
                g::OBJECT_ARRAY_VOID | g::OBJECT_ARRAY_BOOL => {
                    if reference.is_null() { packet.kind = g::REF_NULL; }
                    else {
                        let Some(ids) = object_arrays::input(env, receiver, session, &method, reference) else {
                            eprintln!("DDB unsupported JNI object array: exact type, element identity or length refused");
                            return None;
                        };
                        packet.kind = g::REF_OBJECT_ARRAY;
                        packet.owner = method.reference_class;
                        packet.args[0] = ids.len() as i64;
                        object_array = Some(ids);
                    }
                },
                23 | 24 | 27 | 28 => {
                    if reference.is_null() { packet.kind = g::REF_NULL; }
                    else {
                        let (kind, _) = g::array_signature(method.signature)?;
                        let Some(values) = arrays::input(env, reference, kind) else {
                            eprintln!("DDB unsupported JNI array argument: type, length, or region exceeds admitted bounds");
                            return None;
                        };
                        packet.kind = kind;
                        packet.args = [values.len() as i64, 0, 0];
                        array = Some(values);
                    }
                },
                g::CONTEXT_ASSETS => {
                    context::admitted(env, reference)?;
                    let actual=table.get_object_class?(env,reference);
                    if actual.is_null(){return None;}
                    let actual=LocalRef{table,env,reference:actual};
                    packet.owner=(0..session.plan.class_count)
                        .find(|&owner|same(env,actual.reference,session.classes[owner])!=0).unwrap_or(g::NO_OWNER);
                    packet.alias=!method.is_static && same(env,receiver,reference)!=0;
                    packet.kind=g::REF_CONTEXT;
                },
                29 | 35 => {
                    if admitted_asset_manager(env, reference).is_none() {
                        eprintln!("DDB unsupported JNI AssetManager argument: not the current admitted package asset manager");
                        return None;
                    }
                    packet.kind = g::REF_ASSET;
                },
                22 | 36..=38 => {
                    let Some(snapshot) = surface_snapshot(env, reference) else {
                        eprintln!("DDB unsupported JNI Surface argument: invalid managed Surface identity or geometry");
                        return None;
                    };
                    packet.kind = g::REF_SURFACE;
                    if g::surface_int_signature(method.signature) {
                        packet.surface_int = Some(i32::try_from(args[0]).ok()?);
                    }
                    packet.args = snapshot;
                },
                _ => return None,
            }
        }
        let second = match (method.signature, second) {
            (34, Some(second)) => {
                let mut header = g::SecondString::absent();
                let mut data = None;
                if !second.is_null() {
                    let Some(value) = string_data(env, second) else {
                        eprintln!("DDB unsupported JNI second String argument: exceeds bounds or actual JNI conversion failed");
                        return None;
                    };
                    header.kind = g::REF_STRING;
                    header.utf16 = value.0.len();
                    header.utf8 = value.1.len();
                    let first = reference?;
                    header.alias = !first.is_null() && same(env, first, second) != 0;
                    data = Some(value);
                }
                if !header.valid(packet) { return None; }
                Some((header, data))
            }
            (34, None) | (_, Some(_)) => return None,
            _ => None,
        };
        if !method.valid_packet(packet, session.plan.class_count) || !no_exception(table, env) { return None; }
        let mut reader = io::stdin().lock();
        let mut writer = io::stdout().lock();
        let [a,b,c] = packet.args;
        write!(writer, "JVM_GENERAL_CALL {id} {a} {b} {c} {} {} {} {} {}",
            packet.kind, packet.owner, u8::from(packet.alias), packet.utf16, packet.utf8).ok()?;
        if let Some(value) = packet.surface_int { write!(writer, " {value}").ok()?; }
        writer.write_all(b"\n").ok()?;
        if let Some((units, bytes)) = string {
            for unit in units { write!(writer, "{unit:04x}").ok()?; }
            writer.write_all(b"\n").ok()?;
            for byte in bytes { write!(writer, "{byte:02x}").ok()?; }
            writer.write_all(b"\n").ok()?;
        }
        if let Some((header, data)) = second {
            writeln!(writer, "SECOND_STRING {} {} {} {}", header.kind, u8::from(header.alias), header.utf16, header.utf8).ok()?;
            if let Some((units, bytes)) = data {
                for unit in units { write!(writer, "{unit:04x}").ok()?; }
                writer.write_all(b"\n").ok()?;
                for byte in bytes { write!(writer, "{byte:02x}").ok()?; }
                writer.write_all(b"\n").ok()?;
            }
        }
        if let Some(ids) = object_array {
            for id in ids { write!(writer, "{id:02x}").ok()?; }
            writer.write_all(b"\n").ok()?;
        }
        if let Some(values) = array { arrays::write_payload(&mut writer, packet.kind, &values)?; }
        writer.flush().ok()?;
        if matches!(method.signature, 30 | 31) {
            return strings::finish(env, method.signature, packet, reference, &mut reader);
        }
        if g::array_signature(method.signature).is_some() {
            return arrays::finish(env, method.signature, packet, reference, &mut reader);
        }
        let response = if method.signature==g::CONTEXT_ASSETS {
            context::reply(env,reference?,&mut reader,&mut writer)?
        } else { threads::scalar_reply(session.vm, method.signature, (!method.is_static).then_some((env, class, receiver)), &mut reader, &mut writer)? };
        let result = response.strip_prefix("GENERAL_RETURN ")?.parse::<i64>().ok()?;
        // A concurrent release/geometry change during the scoped native
        // call invalidates any staged frame, even if the guest completed.
        if packet.kind == g::REF_SURFACE && surface_snapshot(env, reference?) != Some(packet.args) {
            eprintln!("DDB managed Surface changed or retired during native presentation");
            return None;
        }
        if packet.kind == g::REF_ASSET && admitted_asset_manager(env, reference?).is_none() {
            eprintln!("DDB admitted AssetManager retired during native call");
            return None;
        }
        g::result_valid(method.signature, result).then_some(Outcome::Scalar(result))
    }));
    outcome.flatten().unwrap_or_else(|| {
        eprintln!("DDB native call refused: scoped JNI argument, receiver, or guest execution failed");
        std::process::abort()
    })
}

unsafe fn invoke(env: *mut Env, receiver: Handle, id: usize, args: [i64; 3], reference: Option<Handle>) -> i64 {
    match invoke_any(env, receiver, id, args, reference, None, None) {
        Outcome::Scalar(value) => value,
        Outcome::Reference(_) => std::process::abort(),
    }
}
unsafe fn invoke_ref(env: *mut Env, receiver: Handle, id: usize, reference: Option<Handle>) -> Handle {
    match invoke_any(env, receiver, id, [0; 3], reference, None, None) {
        Outcome::Reference(handle) => handle,
        Outcome::Scalar(_) => std::process::abort(),
    }
}

// Descriptor-correct static/instance JNI trampolines. Each method has its
// own const ID even when different classes declare the exact same signature.
unsafe extern "system" fn call_nv<const ID: usize>(env: *mut Env, receiver: Handle) {
    let _ = invoke(env, receiver, ID, [0, 0, 0], None);
}
unsafe extern "system" fn call_ni<const ID: usize>(env: *mut Env, receiver: Handle) -> i32 {
    invoke(env, receiver, ID, [0, 0, 0], None) as i32
}
unsafe extern "system" fn call_nj<const ID: usize>(env: *mut Env, receiver: Handle) -> i64 {
    invoke(env, receiver, ID, [0, 0, 0], None)
}
unsafe extern "system" fn call_nz<const ID: usize>(env: *mut Env, receiver: Handle) -> u8 {
    invoke(env, receiver, ID, [0, 0, 0], None) as u8
}
unsafe extern "system" fn call_iv<const ID: usize>(env: *mut Env, receiver: Handle, value: i32) {
    let _ = invoke(env, receiver, ID, [i64::from(value), 0, 0], None);
}
unsafe extern "system" fn call_ii<const ID: usize>(env: *mut Env, receiver: Handle, value: i32) -> i32 {
    invoke(env, receiver, ID, [i64::from(value), 0, 0], None) as i32
}
unsafe extern "system" fn call_ij<const ID: usize>(env: *mut Env, receiver: Handle, value: i32) -> i64 {
    invoke(env, receiver, ID, [i64::from(value), 0, 0], None)
}
unsafe extern "system" fn call_iz<const ID: usize>(env: *mut Env, receiver: Handle, value: i32) -> u8 {
    invoke(env, receiver, ID, [i64::from(value), 0, 0], None) as u8
}
unsafe extern "system" fn call_jv<const ID: usize>(env: *mut Env, receiver: Handle, value: i64) {
    let _ = invoke(env, receiver, ID, [value, 0, 0], None);
}
unsafe extern "system" fn call_ji<const ID: usize>(env: *mut Env, receiver: Handle, value: i64) -> i32 {
    invoke(env, receiver, ID, [value, 0, 0], None) as i32
}
unsafe extern "system" fn call_jj<const ID: usize>(env: *mut Env, receiver: Handle, value: i64) -> i64 {
    invoke(env, receiver, ID, [value, 0, 0], None)
}
unsafe extern "system" fn call_jz<const ID: usize>(env: *mut Env, receiver: Handle, value: i64) -> u8 {
    invoke(env, receiver, ID, [value, 0, 0], None) as u8
}
unsafe extern "system" fn call_zv<const ID: usize>(env: *mut Env, receiver: Handle, value: u8) {
    let _ = invoke(env, receiver, ID, [i64::from(value), 0, 0], None);
}
unsafe extern "system" fn call_zi<const ID: usize>(env: *mut Env, receiver: Handle, value: u8) -> i32 {
    invoke(env, receiver, ID, [i64::from(value), 0, 0], None) as i32
}
unsafe extern "system" fn call_zj<const ID: usize>(env: *mut Env, receiver: Handle, value: u8) -> i64 {
    invoke(env, receiver, ID, [i64::from(value), 0, 0], None)
}
unsafe extern "system" fn call_zz<const ID: usize>(env: *mut Env, receiver: Handle, value: u8) -> u8 {
    invoke(env, receiver, ID, [i64::from(value), 0, 0], None) as u8
}

unsafe extern "system" fn call_string<const ID: usize>(env: *mut Env, receiver: Handle, string: Handle) {
    let _ = invoke(env, receiver, ID, [0, 0, 0], Some(string));
}
unsafe extern "system" fn call_isj<const ID: usize>(env: *mut Env, receiver: Handle, a: i32, string: Handle, b: i64) {
    let _ = invoke(env, receiver, ID, [i64::from(a), b, 0], Some(string));
}
unsafe extern "system" fn call_two_int<const ID: usize>(env: *mut Env, receiver: Handle, a: i32, b: i32) {
    let _ = invoke(env, receiver, ID, [i64::from(a), i64::from(b), 0], None);
}
unsafe extern "system" fn call_two_long<const ID: usize>(env: *mut Env, receiver: Handle, a: i64, b: i64) {
    let _ = invoke(env, receiver, ID, [a, b, 0], None);
}
unsafe extern "system" fn call_jjz<const ID: usize>(env: *mut Env, receiver: Handle, a: i64, b: i64, c: u8) {
    let _ = invoke(env, receiver, ID, [a, b, i64::from(c)], None);
}

unsafe extern "system" fn call_surface<const ID: usize>(env: *mut Env, receiver: Handle, surface: Handle) -> i32 {
    invoke(env, receiver, ID, [0, 0, 0], Some(surface)) as i32
}

unsafe extern "system" fn call_new_reference<const ID: usize>(env: *mut Env, receiver: Handle) -> Handle {
    invoke_ref(env, receiver, ID, None)
}
unsafe extern "system" fn call_reference_return<const ID: usize>(env: *mut Env, receiver: Handle, array: Handle) -> Handle {
    invoke_ref(env, receiver, ID, Some(array))
}

unsafe extern "system" fn call_jjjs<const ID: usize>(env: *mut Env, receiver: Handle, a: i64, b: i64, c: i64, string: Handle) {
    let _ = invoke(env, receiver, ID, [a, b, c], Some(string));
}
unsafe extern "system" fn call_jjs<const ID: usize>(env: *mut Env, receiver: Handle, a: i64, b: i64, string: Handle) {
    let _ = invoke(env, receiver, ID, [a, b, 0], Some(string));
}
unsafe extern "system" fn call_issj<const ID: usize>(env: *mut Env, receiver: Handle, a: i32, first: Handle, second: Handle, b: i64) {
    let _ = invoke_any(env, receiver, ID, [i64::from(a), b, 0], Some(first), Some(second), None);
}

unsafe extern "system" fn call_int_surface_void<const ID: usize>(env: *mut Env, receiver: Handle, value: i32, surface: Handle) {
    let _ = invoke(env, receiver, ID, [i64::from(value), 0, 0], Some(surface));
}
unsafe extern "system" fn call_int_surface_bool<const ID: usize>(env: *mut Env, receiver: Handle, value: i32, surface: Handle) -> u8 {
    invoke(env, receiver, ID, [i64::from(value), 0, 0], Some(surface)) as u8
}

unsafe extern "system" fn call_app_ref_bool<const ID: usize>(env: *mut Env, receiver: Handle, reference: Handle) -> u8 {
    invoke(env, receiver, ID, [0; 3], Some(reference)) as u8
}

macro_rules! multi_trampoline {
    ($name:ident, $result:ty, $($arg:ident),+) => {
        unsafe extern "system" fn $name<const ID: usize>(env: *mut Env, receiver: Handle, $($arg: Handle),+) -> $result {
            let mut values = [ptr::null_mut(); 3];
            for (slot, value) in values.iter_mut().zip([$($arg),+]) { *slot = value; }
            let Outcome::Scalar(result) = invoke_any(env, receiver, ID, [0; 3], None, None, Some(values))
                else { std::process::abort(); };
            <$result as MultiReturn>::value(result)
        }
    };
}
trait MultiReturn { fn value(result: i64) -> Self; }
impl MultiReturn for () { fn value(_: i64) {} }
impl MultiReturn for u8 { fn value(result: i64) -> Self { result as u8 } }
multi_trampoline!(call_app_refs_2_void, (), a, b);
multi_trampoline!(call_app_refs_2_bool, u8, a, b);
multi_trampoline!(call_app_refs_3_void, (), a, b, c);
multi_trampoline!(call_app_refs_3_bool, u8, a, b, c);

fn object_array_thread() {
    if BOOT_OWNER.get() != Some(&thread::current().id()) {
        eprintln!("DDB JNI object array call refused: foreign owner thread");
        std::process::abort();
    }
}
unsafe extern "system" fn call_object_array_void<const ID:usize>(env:*mut Env,receiver:Handle,array:Handle) {
    object_array_thread();
    let _=invoke(env,receiver,ID,[0;3],Some(array));
}
unsafe extern "system" fn call_object_array_bool<const ID:usize>(env:*mut Env,receiver:Handle,array:Handle)->u8 {
    object_array_thread();
    invoke(env,receiver,ID,[0;3],Some(array)) as u8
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
        16 | 21 | g::APP_REF_VOID => slots!(call_string), // jstring and jobject share the JNI handle ABI.
        17 => slots!(call_isj),
        18 => slots!(call_two_int),
        19 => slots!(call_two_long),
        20 => slots!(call_jjz),
        22 | 29 | g::CONTEXT_ASSETS => slots!(call_surface), // same typed jobject -> jint ABI, distinct admission rules.
        23 | 24 => slots!(call_string), // primitive array and object handle same ABI; true array transport selected by exact descriptor.
        25 | 26 | 30 => slots!(call_new_reference),
        27 | 28 | 31 => slots!(call_reference_return),
        32 => slots!(call_jjjs),
        33 => slots!(call_jjs),
        34 => slots!(call_issj),
        35 | 36 => slots!(call_string), // jobject -> void, exact service role validated separately.
        37 => slots!(call_int_surface_void),
        38 => slots!(call_int_surface_bool),
        g::APP_REF_BOOL => slots!(call_app_ref_bool),
        g::OBJECT_ARRAY_VOID => slots!(call_object_array_void),
        g::OBJECT_ARRAY_BOOL => slots!(call_object_array_bool),
        g::APP_REFS_2_VOID => slots!(call_app_refs_2_void),
        g::APP_REFS_2_BOOL => slots!(call_app_refs_2_bool),
        g::APP_REFS_3_VOID => slots!(call_app_refs_3_void),
        g::APP_REFS_3_BOOL => slots!(call_app_refs_3_bool),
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
    let vm = threads::owner_vm(env)?;
    let mut session = Session { plan, vm, classes: [ptr::null_mut(); MAX_CLASSES], registered: [false; MAX_CLASSES] };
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
            let mut declarations = Vec::new();
            for (id, method) in session.plan.methods[..session.plan.method_count].iter().enumerate() {
                if method.owner != owner { continue; }
                let mut signature = [0u8; g::MAX_DESCRIPTOR];
                let mut scratch = [0u8; g::MAX_DESCRIPTOR];
                let descriptor = method.descriptor(&session.plan, &mut scratch)?;
                signature[..descriptor.len()].copy_from_slice(descriptor);
                declarations.push((method.name.as_ptr().cast(), signature, trampoline(method.signature, id)?));
            }
            if declarations.is_empty() { continue; }
            // Keep each complete, NUL-terminated descriptor in stable owned
            // storage until the synchronous RegisterNatives returns.
            let entries: Vec<_> = declarations.iter().map(|(name, signature, function)| NativeMethod {
                name: *name, signature: signature.as_ptr().cast(), function: *function,
            }).collect();
            if register(env, session.classes[owner], entries.as_ptr(), entries.len() as i32) != 0 {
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
