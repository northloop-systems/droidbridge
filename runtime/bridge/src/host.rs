use std::{ffi::CString, cell::Cell, io::{self, BufRead, Read, Write}, ptr, sync::{OnceLock, atomic::{AtomicBool, Ordering}}, thread::{self, ThreadId}};
use ddb_fixture_jni::{self as abi, Env, Handle, Native, NativeMethod};

mod general_host;

fn read_line(reader: &mut impl BufRead) -> io::Result<String> {
    let mut line = String::new();
    (&mut *reader).take(80).read_line(&mut line)?;
    if !line.ends_with('\n') {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "incomplete fixture message"));
    }
    line.pop();
    Ok(line)
}

fn request(out: &mut impl Write, text: &str) -> io::Result<()> {
    writeln!(out, "{text}")?;
    out.flush()
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

struct LocalRef<'a> {
    table: &'a Native,
    env: *mut Env,
    reference: Handle,
}

impl Drop for LocalRef<'_> {
    fn drop(&mut self) {
        if let Some(delete) = self.table.delete_local_ref {
            // JNI local on the same thread and inside the current JNI call.
            unsafe { delete(self.env, self.reference) };
        }
    }
}

unsafe fn no_exception(table: &Native, env: *mut Env) -> bool {
    table.exception_check.is_some_and(|check| check(env) == 0)
}

unsafe fn run(env: *mut Env, value: i32, string: Handle) -> io::Result<i32> {
    let table = abi::table(env).ok_or_else(|| invalid("missing actual JVM table"))?;
    let mut reader = io::stdin().lock();
    let mut writer = io::stdout().lock();
    request(&mut writer, &format!("JVM_REQUEST {value}"))?;
    if read_line(&mut reader)? != "GET_VERSION" {
        return Err(invalid("expected guest GetVersion"));
    }
    let version = table.get_version.ok_or_else(|| invalid("missing actual JVM GetVersion"))?(env);
    if version <= 0 {
        return Err(invalid("JVM returned invalid version"));
    }
    request(&mut writer, &format!("JVM_VERSION {version}"))?;

    if read_line(&mut reader)? != "GET_OBJECT_CLASS" || string.is_null() {
        return Err(invalid("expected guest GetObjectClass with live string"));
    }
    let class = table.get_object_class.ok_or_else(|| invalid("missing actual JVM GetObjectClass"))?(env, string);
    if class.is_null() {
        return Err(invalid("JVM did not return a local class"));
    }
    let class = LocalRef { table, env, reference: class };
    if !no_exception(table, env) { return Err(invalid("JVM GetObjectClass exception")); }
    request(&mut writer, "JVM_CLASS 1")?;

    if read_line(&mut reader)? != "GET_METHOD_ID length ()I" {
        return Err(invalid("expected guest String.length method lookup"));
    }
    let method = table.get_method_id.ok_or_else(|| invalid("missing actual JVM GetMethodID"))?(
        env, class.reference, abi::LENGTH_NAME.as_ptr().cast(), abi::LENGTH_SIG.as_ptr().cast(),
    );
    if method.is_null() || !no_exception(table, env) { return Err(invalid("JVM method lookup failed")); }
    request(&mut writer, "JVM_METHOD 1")?;

    if read_line(&mut reader)? != "CALL_INT_METHOD_A" {
        return Err(invalid("expected guest CallIntMethodA"));
    }
    let length = table.call_int_method_a.ok_or_else(|| invalid("missing actual JVM CallIntMethodA"))?(
        env, string, method, ptr::null(),
    );
    if length < 0 || !no_exception(table, env) { return Err(invalid("JVM invocation failed")); }
    request(&mut writer, &format!("JVM_INT {length}"))?;

    let response = read_line(&mut reader)?;
    response.strip_prefix("RETURN ").and_then(|value| value.parse().ok())
        .ok_or_else(|| invalid("unexpected guest result"))
}

/// Scalar callbacks contain no object arguments and share only signed values.
/// A transport fault has no valid substitute return value; stop the isolated
/// process rather than pretending that the native method succeeded.
fn scalar(slot: usize, value: i32) -> i32 {
    let mut reader = io::stdin().lock();
    let mut writer = io::stdout().lock();
    request(&mut writer, &format!("JVM_SCALAR {slot} {value}"))
        .and_then(|()| read_line(&mut reader))
        .ok().and_then(|line| line.strip_prefix("SCALAR_RETURN ")?.parse::<i32>().ok())
        .unwrap_or_else(|| std::process::abort())
}

fn scalar_checked(class: Handle, slot: usize, value: i32) -> i32 {
    if class.is_null() || FINISHED.load(Ordering::Acquire) || BOOT_OWNER.get() != Some(&thread::current().id()) {
        std::process::abort();
    }
    enter(|| scalar(slot, value)).unwrap_or_else(|| std::process::abort())
}

unsafe extern "system" fn noarg_int(_: *mut Env, class: Handle) -> i32 {
    scalar_checked(class, 1, 0)
}
unsafe extern "system" fn int_int(_: *mut Env, class: Handle, value: i32) -> i32 {
    scalar_checked(class, 2, value)
}
unsafe extern "system" fn noarg_void(_: *mut Env, class: Handle) {
    if scalar_checked(class, 3, 0) != 0 { std::process::abort(); }
}

static INSTALLED_MODE: OnceLock<bool> = OnceLock::new();
static FINISHED: AtomicBool = AtomicBool::new(false);
static BOOT_OWNER: OnceLock<ThreadId> = OnceLock::new();
thread_local! { static JNI_ACTIVE: Cell<bool> = const { Cell::new(false) }; }

fn enter<T>(call: impl FnOnce() -> T) -> Option<T> {
    JNI_ACTIVE.with(|active| {
        if active.replace(true) { return None; }
        struct Reset<'a>(&'a Cell<bool>);
        impl Drop for Reset<'_> {
            fn drop(&mut self) { self.0.set(false); }
        }
        let _lease = Reset(active);
        Some(call())
    })
}

unsafe extern "system" fn bridge(env: *mut Env, class: Handle, value: i32, string: Handle) -> i32 {
    if class.is_null() || string.is_null() || BOOT_OWNER.get() != Some(&thread::current().id()) { return -1; }
    enter(|| run(env, value, string).unwrap_or(-2)).unwrap_or(-3)
}

unsafe fn get_assets<'a>(
    table: &'a Native, env: *mut Env, activity: Handle, class: Handle,
) -> Option<LocalRef<'a>> {
    const GET_ASSETS: &[u8] = b"getAssets\0";
    const GET_ASSETS_SIG: &[u8] = b"()Landroid/content/res/AssetManager;\0";
    const ASSET_CLASS: &[u8] = b"android/content/res/AssetManager\0";
    let method = table.get_method_id?(env, class, GET_ASSETS.as_ptr().cast(), GET_ASSETS_SIG.as_ptr().cast());
    if method.is_null() || !no_exception(table, env) { return None; }
    let reference = table.call_object_method_a?(env, activity, method, ptr::null());
    if reference.is_null() { return None; }
    let assets = LocalRef { table, env, reference };
    if !no_exception(table, env) { return None; }

    let reference = table.find_class?(env, ASSET_CLASS.as_ptr().cast());
    if reference.is_null() { return None; }
    let asset_type = LocalRef { table, env, reference };
    if !no_exception(table, env) || table.is_instance_of?(env, assets.reference, asset_type.reference) == 0
        || !no_exception(table, env)
    {
        return None;
    }
    Some(assets)
}

unsafe fn jni_name(env: *mut Env, table: &Native, value: Handle, max: i32) -> Option<CString> {
    if value.is_null() { return None; }
    let len = table.get_string_utf_length?(env, value);
    if !(1..=max).contains(&len) || !no_exception(table, env) { return None; }
    let borrow = table.get_string_utf_chars?;
    let release = table.release_string_utf_chars?;
    let chars = borrow(env, value, ptr::null_mut());
    if chars.is_null() { return None; }
    let bytes = std::slice::from_raw_parts(chars.cast::<u8>(), len as usize).to_vec();
    release(env, value, chars);
    CString::new(bytes).ok()
}

unsafe fn register(
    env: *mut Env, activity: Handle, supplied_class: Handle, name: Handle, native_name: Handle,
) -> Option<()> {
    let table = abi::table(env)?;
    if (activity.is_null() == supplied_class.is_null()) || !no_exception(table, env) { return None; }
    let class_name = jni_name(env, table, name, 240)?;
    let declaration_names = jni_name(env, table, native_name, 259)?;
    let fields: Vec<_> = declaration_names.to_str().ok()?.split(',').collect();
    if fields.len() != abi::MAX_RECORDS || fields.iter().all(|&name| name == "-") { return None; }
    let installed = fields[0] == "-";
    if !supplied_class.is_null() && !installed { return None; }
    let mut names = Vec::with_capacity(abi::MAX_RECORDS);
    for &name in &fields {
        if name == "-" { names.push(None); continue; }
        if !abi::valid_identifier(name.as_bytes()) || fields.iter().filter(|&&f| f == name).count() != 1 {
            return None;
        }
        names.push(Some(CString::new(name).ok()?));
    }
    if !abi::valid_class(class_name.as_bytes()) {
        return None;
    }
    let unregister = table.unregister_natives?;
    table.delete_local_ref?;
    // The conventional authored runner receives a live Activity. The
    // installed loader may instead receive an already resolved, not yet
    // initialized class: Java reflection validated its exact declarations.
    // A JNI parameter is owned by the current JVM native frame, so only a
    // local reference we actually acquired is deleted explicitly.
    let owned = if supplied_class.is_null() {
        let reference = table.get_object_class?(env, activity);
        if reference.is_null() { return None; }
        Some(LocalRef { table, env, reference })
    } else { None };
    let class = owned.as_ref().map_or(supplied_class, |reference| reference.reference);
    if !no_exception(table, env) { return None; }
    let mut native = Vec::with_capacity(abi::MAX_RECORDS);
    let functions = [bridge as abi::BridgeFn as Handle, noarg_int as abi::NoArgIntFn as Handle,
        int_int as abi::IntFn as Handle, noarg_void as abi::NoArgVoidFn as Handle];
    for (slot, name) in names.iter().enumerate() {
        let Some(name) = name else { continue; };
        let signature = abi::DESCRIPTORS[slot].as_ptr().cast();
        // GetStaticMethodID initializes a class. Do not call it for the
        // loadLibrary path; RegisterNatives performs the actual JVM binding
        // against the Class parameter validated by trusted reflection.
        if supplied_class.is_null() {
            let method = table.get_static_method_id?(env, class, name.as_ptr(), signature);
            if method.is_null() || !no_exception(table, env) { return None; }
        }
        native.push(NativeMethod { name: name.as_ptr(), signature, function: functions[slot] });
    }
    let mut reader = io::stdin().lock();
    let mut writer = io::stdout().lock();
    request(&mut writer, &format!("JVM_BOOTSTRAP {} {}",
        class_name.to_str().ok()?, declaration_names.to_str().ok()?)).ok()?;
    let asset_ref = match read_line(&mut reader).ok()?.as_str() {
        "REGISTER_GO" => None,
        "REGISTER_GO_ASSETS" if supplied_class.is_null() => Some(get_assets(table, env, activity, class)?),
        _ => return None,
    };
    if table.register_natives?(env, class, native.as_ptr(), native.len() as i32) != 0 { return None; }
    // Keeping the actual local AssetManager reference alive until the guest
    // reports that its asset proof and detach are complete. No host pointer
    // or private Java data gets put on the runtime transport.
    let acknowledged = (|| {
        request(&mut writer, "JVM_REGISTERED").ok()?;
        if asset_ref.is_some() {
            request(&mut writer, "JVM_ASSET_REF_READY").ok()?;
        }
        (read_line(&mut reader).ok()?.as_str() == "REGISTER_ACK").then_some(())
    })();
    if acknowledged.is_none() {
        unregister(env, class);
    }
    drop(asset_ref);
    acknowledged?;
    INSTALLED_MODE.set(installed).ok()?;
    Some(())
}

/// The conventionally linked instance bootstrap is called inside the admitted
/// signed Activity after startup. RegisterNatives binds its actual static
/// native bridge, on the same thread and only once.
#[no_mangle]
pub unsafe extern "system" fn Java_ddb_runtime_NativeBootstrap_bind(
    env: *mut Env, _class: Handle, activity: Handle, class_name: Handle, method_name: Handle,
) -> u8 {
    u8::from(enter(|| {
        BOOT_OWNER.set(thread::current().id()).ok()?;
        register(env, activity, ptr::null_mut(), class_name, method_name)
    }).flatten().is_some())
}


/// Bound only by the trusted runtime, using the actual app Class resolved
/// without initialization. Object/asset-bearing fixture mode is forbidden.
#[no_mangle]
pub unsafe extern "system" fn Java_ddb_runtime_NativeBootstrap_bindInstalledClass(
    env: *mut Env, _class: Handle, admitted_class: Handle, class_name: Handle, method_name: Handle,
) -> u8 {
    u8::from(enter(|| {
        BOOT_OWNER.set(thread::current().id()).ok()?;
        register(env, ptr::null_mut(), admitted_class, class_name, method_name)
    }).flatten().is_some())
}

/// Trusted InstalledLauncher calls this after the admitted Activity completes.
/// The supervisor must first confirm the actual ARM64 process ended cleanly.
#[no_mangle]
pub unsafe extern "system" fn Java_ddb_runtime_NativeBootstrap_completeInstalled(
    env: *mut Env, _class: Handle,
) -> u8 {
    u8::from(enter(|| {
        if BOOT_OWNER.get() != Some(&thread::current().id()) || INSTALLED_MODE.get() != Some(&true)
            || FINISHED.swap(true, Ordering::AcqRel) || !no_exception(abi::table(env)?, env) {
            return None;
        }
        general_host::release_if_present(env)?;
        let mut reader = io::stdin().lock();
        let mut writer = io::stdout().lock();
        request(&mut writer, "JVM_DONE").ok()?;
        (read_line(&mut reader).ok()?.as_str() == "INSTALLED_ACK").then_some(())
    }).flatten().is_some())
}
