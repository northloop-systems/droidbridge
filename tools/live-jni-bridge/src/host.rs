use std::{cell::Cell, io::{self, BufRead, Read, Write}, ptr, sync::OnceLock, thread::{self, ThreadId}};
use ddb_fixture_jni::{self as abi, Env, Handle, Native, NativeMethod};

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

unsafe fn register(env: *mut Env, activity: Handle) -> Option<()> {
    let table = abi::table(env)?;
    if activity.is_null() || !no_exception(table, env) { return None; }
    let unregister = table.unregister_natives?;
    table.delete_local_ref?;
    // The admitted Activity called this during onCreate. Its class comes
    // from that actual HotSpot receiver, and initialization already ran.
    let reference = table.get_object_class?(env, activity);
    if reference.is_null() { return None; }
    let class = LocalRef { table, env, reference };
    if !no_exception(table, env) { return None; }
    let method = table.get_static_method_id?(
        env, class.reference, abi::BRIDGE_NAME.as_ptr().cast(), abi::BRIDGE_SIG.as_ptr().cast(),
    );
    if method.is_null() || !no_exception(table, env) { return None; }
    let mut reader = io::stdin().lock();
    let mut writer = io::stdout().lock();
    request(&mut writer, "JVM_BOOTSTRAP").ok()?;
    let asset_ref = match read_line(&mut reader).ok()?.as_str() {
        "REGISTER_GO" => None,
        "REGISTER_GO_ASSETS" => Some(get_assets(table, env, activity, class.reference)?),
        _ => return None,
    };
    let bridge: abi::BridgeFn = bridge;
    let native = NativeMethod {
        name: abi::BRIDGE_NAME.as_ptr().cast(),
        signature: abi::BRIDGE_SIG.as_ptr().cast(),
        function: bridge as Handle,
    };
    if table.register_natives?(env, class.reference, &native, 1) != 0 { return None; }
    // Keeping the actual local AssetManager reference alive until the guest
    // reports that its asset proof and detach are complete. No host pointer
    // or private Java data gets put on the runtime transport.
    let acknowledged = (|| {
        request(&mut writer, "JVM_REGISTERED nativeBridge (ILjava/lang/String;)I").ok()?;
        if asset_ref.is_some() {
            request(&mut writer, "JVM_ASSET_REF_READY").ok()?;
        }
        (read_line(&mut reader).ok()?.as_str() == "REGISTER_ACK").then_some(())
    })();
    if acknowledged.is_none() {
        unregister(env, class.reference);
    }
    drop(asset_ref);
    acknowledged
}

/// The conventionally linked instance bootstrap is called inside the admitted
/// signed Activity after startup. RegisterNatives binds its actual static
/// native bridge, on the same thread and only once.
#[no_mangle]
pub unsafe extern "system" fn Java_org_northloop_ddb_fixture_BootActivity_bindBridge(
    env: *mut Env, activity: Handle,
) -> u8 {
    u8::from(enter(|| {
        BOOT_OWNER.set(thread::current().id()).ok()?;
        register(env, activity)
    }).flatten().is_some())
}
