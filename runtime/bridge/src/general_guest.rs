//! Installed developer-native worker: one real module, many admitted classes
//! and typed primitive methods. No app pointer is sent over the transport.
use super::{abi, Env, Handle, Native, NativeMethod, Vm, Invoke, OnLoadFn, emit, read_name, equals, dlopen, dlsym};
use abi::general::{self as g, Plan, MAX_CLASSES, MAX_METHODS, MAX_CALLS};
use core::{ffi::c_char, ptr::{self, null_mut}};

mod arrays;
mod threads;
mod strings;
mod callbacks;
mod reflection;
mod workers;
mod input;
mod softinput;
mod clipboard;
mod inspect;
mod app;
mod patch;
mod refresh;
mod audio;
mod keychain;
mod play;
mod pool;
mod trust;

unsafe extern "system" fn report_fatal(_: *mut Env, message: *const u8) -> ! {
    unsafe {
        super::write(2, b"JNI FatalError: ".as_ptr(), 16);
        if !message.is_null() {
            let mut len = 0;
            while len < 1024 && *message.add(len) != 0 { len += 1; }
            super::write(2, message, len);
        }
        super::write(2, b"\n".as_ptr(), 1);
        extern "C" { fn _exit(status: i32) -> !; }
        _exit(87)
    }
}

#[repr(C)]
struct State {
    prefix: Env,
    plan: Plan,
    native: [Handle; MAX_METHODS],
    class_tokens: [u8; MAX_CLASSES],
    startup_live: [bool; MAX_CLASSES],
    receiver_tokens: [u8; MAX_CALLS],
    argument_tokens: [u8; MAX_CALLS],
    argument_class_tokens: [u8; MAX_CALLS],
    local_class_tokens: [u8; MAX_CALLS],
    active_method: Option<usize>,
    call: usize,
    class_live: bool,
    argument_class_live: bool,
    receiver_live: bool,
    argument_live: bool,
    packet: g::Call,
    utf16: [u16; g::MAX_UTF16],
    utf8: [u8; g::MAX_UTF8 + 1],
    chars_borrowed: bool,
    utf_borrowed: bool,
    arrays: arrays::Arrays,
    strings: strings::Strings,
    second: strings::SecondInput,
    callbacks: callbacks::Callbacks,
    reflection: reflection::Scope,
    ready: bool,
    failed: bool,
}

#[repr(C)]
struct GeneralVm { prefix: Vm, env: *mut Env }

unsafe fn owner_state<'a>(env: *mut Env) -> Option<&'a mut State> {
    threads::owner_env(env).then(|| &mut *env.cast::<State>())
}

unsafe extern "system" fn get_version(env: *mut Env) -> i32 {
    if threads::owner_env(env) { abi::VERSION } else { -1 }
}

static DIAG_CLASSES: &[&[u8]] = &[
    b"java/lang/ClassLoader\0",
    b"java/lang/Class\0",
    b"java/lang/StringBuilder\0",
    b"java/lang/String\0",
    b"java/lang/Object\0",
    b"java/lang/System\0",
    b"java/lang/Throwable\0",
    b"java/lang/Exception\0",
    b"java/lang/Thread\0",
    b"java/lang/Runnable\0",
    b"java/lang/Integer\0",
    b"java/lang/Long\0",
    b"java/lang/Boolean\0",
    b"java/lang/reflect/Method\0",
    b"java/lang/reflect/Field\0",
    b"java/lang/reflect/Constructor\0",
    b"bitter/jnibridge/JNIBridge\0",
    b"android/os/Handler$Callback\0",
    b"android/view/Choreographer$FrameCallback\0",
    b"android/view/Choreographer\0",
    b"com/android/billingclient/api/zzbq\0",
    b"com/epicgames/mobile/eossdk/EOSLog\0",
    b"com/epicgames/mobile/eossdk/EOSLogger\0",
    b"com/epicgames/mobile/eossdk/EOSOverlay\0",
    b"com/epicgames/mobile/eossdk/EOSOverlayWebviewDisplaySettings\0",
    b"java/util/List\0",
    b"com/epicgames/mobile/eossdk/EOSSDK\0",
    b"com/epicgames/mobile/eossdk/EOSOverlay$BrowserStatus\0",
    b"com/epicgames/mobile/eossdk/EOSLog$Category\0",
    b"com/epicgames/mobile/eossdk/EOSLog$Level\0",
    b"com/google/android/gms/tasks/NativeOnCompleteListener\0",
    b"com/google/android/play/core/assetpacks/NativeAssetPackStateUpdateListener\0",
    b"com/google/androidgamesdk/ChoreographerCallback\0",
    b"com/google/androidgamesdk/SwappyDisplayManager\0",
    b"com/google/games/bridge/NativeBridgeActivity\0",
    b"org/fmod/FMODAudioDevice\0",
    b"com/unity3d/player/AudioVolumeHandler\0",
    b"com/unity3d/player/Camera2Wrapper\0",
    b"com/unity3d/player/GoogleARCoreApi\0",
    b"com/unity3d/player/HFPStatus\0",
    b"com/unity3d/player/NativeLoader\0",
    b"com/unity3d/player/OrientationLockListener\0",
    b"com/unity3d/player/ReflectionHelper\0",
    b"com/unity3d/player/SoftInputProvider\0",
    b"com/unity3d/player/UnityCoreAssetPacksStatusCallbacks\0",
    b"com/unity3d/player/UnityPlayer\0",
    b"android/app/Activity\0",
    b"android/app/AppComponentFactory\0",
    b"android/app/Application\0",
    b"android/app/Fragment\0",
    b"android/app/FragmentManager\0",
    b"android/app/FragmentTransaction\0",
    b"android/app/Service\0",
    b"android/content/ActivityNotFoundException\0",
    b"android/content/BroadcastReceiver\0",
    b"android/content/ClipboardManager\0",
    b"android/content/ComponentName\0",
    b"android/content/ContentProvider\0",
    b"android/content/ContentValues\0",
    b"android/content/Context\0",
    b"android/content/ContextWrapper\0",
    b"android/content/Intent\0",
    b"android/content/ServiceConnection\0",
    b"android/content/SharedPreferences\0",
    b"android/content/pm/ActivityInfo\0",
    b"android/content/pm/ApplicationInfo\0",
    b"android/content/pm/ComponentInfo\0",
    b"android/content/pm/PackageInfo\0",
    b"android/content/pm/PackageItemInfo\0",
    b"android/content/pm/PackageManager\0",
    b"android/content/pm/ProviderInfo\0",
    b"android/content/res/AssetManager\0",
    b"android/os/SystemClock\0",
    b"android/os/Looper\0",
    b"android/os/MessageQueue\0",
    b"android/os/Handler\0",
    b"android/os/Message\0",
    b"android/os/HandlerThread\0",
    b"java/util/Scanner\0",
    b"java/util/Locale\0",
    b"java/util/Iterator\0",
    b"java/util/Map\0",
    b"java/util/Set\0",
    b"java/util/HashMap\0",
    b"java/util/ArrayList\0",
    b"java/util/NoSuchElementException\0",
    b"java/util/regex/Pattern\0",
    b"java/io/Closeable\0",
    b"java/io/Reader\0",
    b"java/lang/IllegalStateException\0",
    b"java/io/InputStream\0",
    b"java/io/File\0",
    b"java/io/IOException\0",
    b"java/io/FileInputStream\0",
    b"java/io/BufferedReader\0",
    b"java/io/InputStreamReader\0",
    b"java/lang/CharSequence\0",
    b"android/content/res/Configuration\0",
    b"android/content/res/Resources\0",
    b"android/database/Cursor\0",
    b"android/graphics/Canvas\0",
    b"android/graphics/Paint\0",
    b"android/graphics/Rect\0",
    b"android/hardware/Sensor\0",
    b"android/hardware/SensorEvent\0",
    b"android/hardware/SensorEventListener\0",
    b"android/hardware/SensorManager\0",
    b"android/hardware/display/DisplayManager\0",
    b"android/media/AudioManager\0",
    b"android/media/AudioTrack\0",
    b"android/net/Uri\0",
    b"android/os/Build\0",
    b"android/os/Bundle\0",
    b"android/os/IBinder\0",
    b"android/os/Trace\0",
    b"android/os/Process\0",
    b"android/location/LocationListener\0",
    b"android/location/LocationManager\0",
    b"android/location/Location\0",
    b"android/telephony/PhoneStateListener\0",
    b"android/telephony/TelephonyManager\0",
    b"android/util/DisplayMetrics\0",
    b"android/util/Log\0",
    b"android/view/Choreographer\0",
    b"android/view/ContextThemeWrapper\0",
    b"android/view/Display\0",
    b"android/view/InputEvent\0",
    b"android/view/KeyCharacterMap\0",
    b"android/view/KeyEvent\0",
    b"android/view/LayoutInflater\0",
    b"android/view/MotionEvent\0",
    b"android/view/OrientationEventListener\0",
    b"android/view/Surface\0",
    b"android/view/SurfaceHolder\0",
    b"android/view/SurfaceView\0",
    b"android/view/View\0",
    b"android/view/ViewGroup\0",
    b"android/view/ViewParent\0",
    b"android/view/Window\0",
    b"android/view/WindowManager\0",
    b"android/webkit/WebResourceError\0",
    b"android/webkit/WebResourceRequest\0",
    b"android/webkit/WebView\0",
    b"android/webkit/WebViewClient\0",
    b"android/widget/FrameLayout\0",
    b"javax/net/ssl/TrustManagerFactory\0",
    b"javax/net/ssl/X509TrustManager\0",
    b"javax/net/ssl/TrustManager\0",
    b"java/security/cert/Certificate\0",
    b"java/security/cert/X509Certificate\0",
    b"java/security/KeyStore\0",
    b"com/unity3d/player/UnityPlayerActivity\0",
    b"com/google/games/bridge/HelperFragment\0",
    b"com/google/games/bridge/TokenPendingResult\0",
    b"com/google/games/bridge/TokenResult\0",
    b"com/google/android/gms/common/api/ResultCallback\0",
    b"com/google/android/gms/common/api/ApiException\0",
    b"com/google/android/gms/auth/api/signin/GoogleSignInAccount\0",
    b"com/google/android/gms/games/Games\0",
    b"com/google/android/gms/games/PlayersClient\0",
    b"com/google/android/gms/games/Player\0",
    b"com/google/android/gms/tasks/Tasks\0",
    b"com/google/android/gms/tasks/Task\0",
    b"com/google/android/gms/tasks/OnCompleteListener\0",
    b"com/google/android/gms/tasks/OnSuccessListener\0",
    b"com/google/android/gms/tasks/OnFailureListener\0",
    b"com/ironsource/unity/androidbridge/LevelPlayBridge\0",
    b"com/ironsource/unity/androidbridge/IUnityLevelPlayInitListener\0",
    b"com/ironsource/unity/androidbridge/UnityImpressionDataListener\0",
];
/// Objects that exist only in this process and never expire.
unsafe fn probe_object(h: Handle) -> bool { trust::object(h) || play::object(h) }
/// A viewer window is attached, so the number of calls is not limited.
static mut LIVE: bool = false;
/// Reference tokens are per call. A live session reuses the later half, so
/// references kept from startup stay distinct.
fn call_slot(count: usize) -> usize {
    if count < MAX_CALLS { count } else { MAX_CALLS / 2 + count % (MAX_CALLS / 2) }
}
/// Slots that earlier calls may have handed out.
static mut ISSUED: usize = 0;
unsafe fn diag_text(p: *const c_char) {
    if p.is_null() { return; }
    let mut len = 0;
    let mut hash = 0x811c9dc5u32;
    while len < 240 && *p.add(len) != 0 {
        hash = (hash ^ *p.add(len) as u8 as u32).wrapping_mul(0x01000193);
        len += 1;
    }
    if LIVE {
        // A live session runs for hours; stop repeating per-frame messages.
        static SEEN: [core::sync::atomic::AtomicU32; 1024] = [const { core::sync::atomic::AtomicU32::new(0) }; 1024];
        if SEEN[(hash ^ hash >> 16) as usize % 1024].fetch_add(1, core::sync::atomic::Ordering::Relaxed) >= 100 { return; }
    }
    super::write(2,p.cast(),len);
    super::write(2,b"\n".as_ptr(),1);
}
static DEPTH: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
unsafe extern "system" fn push_frame(env: *mut Env, capacity: i32) -> i32 {
    if !threads::owner_env(env) || !(0..=128).contains(&capacity) || DEPTH.load(core::sync::atomic::Ordering::Relaxed) >= 8 { return -1; }
    DEPTH.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    diag_text(b"push frame\0".as_ptr().cast());
    0
}
unsafe extern "system" fn pop_frame(env: *mut Env, result: Handle) -> Handle {
    if !threads::owner_env(env) || DEPTH.load(core::sync::atomic::Ordering::Relaxed) == 0 { return null_mut(); }
    let depth = DEPTH.fetch_sub(1, core::sync::atomic::Ordering::Relaxed);
    arrays::expire_locals(depth as i32 - 1, result);
    result
}
unsafe extern "system" fn diag_clear(env: *mut Env) {
    let _ = diag_pending(env);
    diag_text(b"exception clear\0".as_ptr().cast());
}
unsafe extern "system" fn diag_pending(env: *mut Env) -> Handle {
    if diag_check(env) != 0 { report_fatal(env, b"pending bridge failure\0".as_ptr()); }
    null_mut()
}
unsafe extern "system" fn diag_check(env: *mut Env) -> u8 {
    owner_state(env).map_or(1, |s| s.failed as u8)
}
unsafe extern "system" fn diag_global(env: *mut Env, h: Handle) -> Handle {
    if arrays::extra(h).is_some() {arrays::retain_global(h); return h;}
    if input::event(h) || probe_object(h) { return h; }
    if diag_class(h) || literal(h) || eos_enum(h) { return h; }
    if let Some(s) = owner_state(env) {
        if s.receiver_tokens[..ISSUED].iter().chain(s.argument_tokens[..ISSUED].iter()).any(|p| ptr::eq(p as *const _ as *const _, h.cast_const())) {
            diag_text(b"probe: retained earlier reference\0".as_ptr().cast());
            return h;
        }
        if !h.is_null() && identity(s, h).is_some() {
            diag_text(b"scoped global alias\0".as_ptr().cast());
            return h;
        }
    }
    if !h.is_null() { if let Some(s) = owner_state(env) { { let msg = b"failure 129\n"; unsafe { super::write(2, msg.as_ptr(), msg.len()); } s.failed = true; } } }
    null_mut()
}
unsafe extern "system" fn diag_drop(env: *mut Env, h: Handle) {
    if arrays::extra(h).is_some() { arrays::release_global(h); return; }
    let _ = diag_global(env, h);
}
static mut INVOKE: Handle = null_mut();
static mut PROXY: i64 = 0;
static mut FRAME_STAGE: u8 = 0;
static POST_FRAME: u8 = 1;
static LONG_VALUE: u8 = 2;
/// Play Core answers asset pack state queries asynchronously. Unity's
/// Addressables startup waits for that answer before it loads any content.
static PACK_STATE: u8 = 3;
/// AssetPackErrorCode.PACK_UNAVAILABLE: Play Core reports this for packs it
/// does not manage, including install-time packs already present as splits.
/// Unity then reads the pack from the installed APKs.
const PACK_UNAVAILABLE: i32 = -2;
/// String.getBytes(charset) on an interned ASCII string.
static GET_BYTES: u8 = 4;
/// new String(bytes, charset). Unity passes all its text to Java this way.
static NEW_STRING: u8 = 5;
unsafe fn string_from_bytes(args: Handle) -> Handle {
    let bytes = play::Args::List(args).get(0) as Handle;
    let Some(size) = arrays::extra(bytes) else { return null_mut(); };
    pool::intern_utf8(core::slice::from_raw_parts(bytes.cast(), size as usize)).unwrap_or(null_mut())
}
static mut PACK_RESULT: Handle = null_mut();
static mut PACK_QUERIES: [Handle; 4] = [null_mut(); 4];
unsafe fn query_pack(args: Handle) {
    #[repr(C)] struct Va { stack:*const Handle, top:*const u8, fp:*const u8, offset:i32, v:i32 }
    let Some(a) = args.cast::<Va>().as_ref() else { return; };
    let name = if a.offset < 0 { *a.top.offset(a.offset as isize).cast::<Handle>() } else { *a.stack };
    if !literal(name) { return; }
    diag_text(b"asset pack state queued\0".as_ptr().cast());
    for i in 0..4 {
        if PACK_QUERIES[i].is_null() { PACK_QUERIES[i] = name; return; }
    }
    diag_text(b"asset pack state queue full\0".as_ptr().cast());
}
/// With a `verbose` file in the live directory, ask the EOS SDK to explain its
/// requests. The game sets its own quieter level during startup.
unsafe fn trace_eos(call: usize) {
    unsafe extern "C" { fn access(path: *const c_char, mode: i32) -> i32; }
    if !LIVE || call % 10 != 0 || access(b"/ddb-live/verbose\0".as_ptr().cast(), 0) != 0 { return; }
    inspect::trace();
    let sdk = dlopen(tag(17).cast(), 2);
    if sdk.is_null() { return; }
    let set = dlsym(sdk, b"EOS_Logging_SetLogLevel\0".as_ptr());
    if set.is_null() { return; }
    let set: unsafe extern "C" fn(i32, i32) -> i32 = core::mem::transmute(set);
    set(i32::MAX, 500);
}
unsafe fn deliver_packs(env: *mut Env) {
    if PACK_RESULT.is_null() { return; }
    let result: unsafe extern "system" fn(*mut Env, Handle, Handle, i32, i32) = core::mem::transmute(PACK_RESULT);
    for i in 0..4 {
        let name = PACK_QUERIES[i];
        if name.is_null() { continue; }
        PACK_QUERIES[i] = null_mut();
        diag_text(b"asset pack state delivered\0".as_ptr().cast());
        diag_text(name.cast());
        result(env, tag(3), name, 0, PACK_UNAVAILABLE);
    }
}
unsafe extern "system" fn frame_long(_: *mut Env, object: Handle, method: Handle, _: Handle) -> i64 {
    if method == ptr::addr_of!(LONG_VALUE) as Handle { refresh::time() } else { input::call_long(object, method) }
}
fn tag(n:usize)->Handle {DIAG_LITERALS[n].as_ptr() as Handle}
unsafe extern "system" fn from_reflected(_: *mut Env, m: Handle) -> Handle { m }
unsafe extern "system" fn to_reflected(_: *mut Env, _: Handle, m: Handle, _: u8) -> Handle { m }
unsafe extern "system" fn set_elem(_: *mut Env,_:Handle,_:i32,_:Handle){}
unsafe extern "system" fn probe_element(env: *mut Env, array: Handle, index: i32) -> Handle {
    if array == tag(13) {
        let Some(&path) = usize::try_from(index).ok().and_then(|i| app::splits().get(i)) else { return null_mut(); };
        diag_text(path.cast());
        return path;
    }
    if let Some(h) = trust::element(array, index).or_else(|| play::element(array, index)) { return h; }
    if FRAME_STAGE >= 2 && array == tag(3) && index == 0 { return tag(4); }
    reflection::element(env, array, index)
}
unsafe extern "system" fn send_probe(env:*mut Env,_:Handle,m:Handle,args:Handle) {
    if m == ptr::addr_of!(PACK_STATE) as Handle { query_pack(args); return; }
    if m == ptr::addr_of!(POST_FRAME) as Handle {
        refresh::request();
        return;
    }
    if softinput::call(m, args) || clipboard::call(m, args) || audio::call(m) { return; }
    if m!=tag(4) || FRAME_STAGE!=1 || INVOKE.is_null() || PROXY==0 {return;}
    FRAME_STAGE=2;
    diag_text(b"probe: dispatch handleMessage\0".as_ptr().cast());
    let cls = find_class(env, b"android/os/Handler$Callback\0".as_ptr().cast());
    let invoke:unsafe extern "system" fn(*mut Env,Handle,i64,Handle,Handle,Handle)->Handle=core::mem::transmute(INVOKE);
    invoke(env,tag(0),PROXY,cls,tag(4),tag(3));
    diag_text(b"probe: dispatch returned\0".as_ptr().cast());
    FRAME_STAGE=3;
    refresh::start(env);
}
unsafe extern "system" fn split_field(_: *mut Env, obj: Handle, field: Handle) -> Handle {
    if obj == tag(11) && field == tag(12) && threads::probe_enabled() { tag(13) } else { null_mut() }
}
unsafe extern "system" fn probe_length(env: *mut Env, array: Handle) -> i32 {
    if array == tag(13) { return app::splits().len() as i32; }
    if let Some(size) = trust::length(array).or_else(|| play::length(array)) { return size; }
    arrays::length(env,array)
}
// Offline probe only. Optional platform services are unavailable.
static EOS_METHODS: &[(&[u8], &[u8])] = &[
    (b"setUserAgent\0", b"(Ljava/lang/String;)V\0"),
    (b"GetOSVersion\0", b"()Ljava/lang/String;\0"),
    (b"GetSalesMarketIdentifier\0", b"()Ljava/lang/String;\0"),
    (b"getDeviceOrientation\0", b"()I\0"),
    (b"LaunchURL\0", b"(Ljava/lang/String;)J\0"),
    (b"PrewarmURL\0", b"(Ljava/lang/String;)J\0"),
    (b"verifyPlatformsOptions\0", b"(Ljava/lang/String;)Z\0"),
    (b"Keychain_ReadValue\0", b"(Ljava/lang/String;)Ljava/lang/String;\0"),
    (b"Keychain_WriteValue\0", b"(Ljava/lang/String;Ljava/lang/String;)Z\0"),
    (b"LoadURL\0", b"(JJLjava/lang/String;[Ljava/lang/String;Ljava/lang/String;Lcom/epicgames/mobile/eossdk/EOSOverlayWebviewDisplaySettings;)V\0"),
    (b"EndWebview\0", b"(JJJ)V\0"),
    (b"EvaluateJS\0", b"(JJJLjava/lang/String;)V\0"),
    (b"GetDPIScale\0", b"(JJ)F\0"),
    (b"GetDisplaySettings\0", b"(JJ)Lcom/epicgames/mobile/eossdk/EOSOverlayWebviewDisplaySettings;\0"),
    (b"GetEnabledForNextLaunch\0", b"()Z\0"),
    (b"GetValidDomains\0", b"()Ljava/util/List;\0"),
    (b"InvokeJavascriptCallback\0", b"(Ljava/lang/String;JJZ)V\0"),
    (b"SetDisplaySettings\0", b"(JJLcom/epicgames/mobile/eossdk/EOSOverlayWebviewDisplaySettings;)Z\0"),
    (b"SetEnabledForNextLaunch\0", b"(Z)V\0"),
    (b"SetValidDomains\0", b"([Ljava/lang/String;)V\0"),
];
static EOS_FIELDS: &[(&[u8], &[u8])] = &[
    (b"BEGIN_LOAD\0", b"Lcom/epicgames/mobile/eossdk/EOSOverlay$BrowserStatus;\0"),
    (b"CLOSED\0", b"Lcom/epicgames/mobile/eossdk/EOSOverlay$BrowserStatus;\0"),
    (b"CRASHED\0", b"Lcom/epicgames/mobile/eossdk/EOSOverlay$BrowserStatus;\0"),
    (b"END_LOAD\0", b"Lcom/epicgames/mobile/eossdk/EOSOverlay$BrowserStatus;\0"),
    (b"LOAD_ERROR\0", b"Lcom/epicgames/mobile/eossdk/EOSOverlay$BrowserStatus;\0"),
    (b"EOS\0", b"Lcom/epicgames/mobile/eossdk/EOSLog$Category;\0"),
    (b"EOS_INTERNAL\0", b"Lcom/epicgames/mobile/eossdk/EOSLog$Category;\0"),
    (b"OVERLAY\0", b"Lcom/epicgames/mobile/eossdk/EOSLog$Category;\0"),
    (b"OVERLAY_INTERNAL\0", b"Lcom/epicgames/mobile/eossdk/EOSLog$Category;\0"),
    (b"DISPLAY\0", b"Lcom/epicgames/mobile/eossdk/EOSLog$Level;\0"),
    (b"ERROR\0", b"Lcom/epicgames/mobile/eossdk/EOSLog$Level;\0"),
    (b"FATAL\0", b"Lcom/epicgames/mobile/eossdk/EOSLog$Level;\0"),
    (b"LOG\0", b"Lcom/epicgames/mobile/eossdk/EOSLog$Level;\0"),
    (b"VERBOSE\0", b"Lcom/epicgames/mobile/eossdk/EOSLog$Level;\0"),
    (b"VERY_VERBOSE\0", b"Lcom/epicgames/mobile/eossdk/EOSLog$Level;\0"),
    (b"WARNING\0", b"Lcom/epicgames/mobile/eossdk/EOSLog$Level;\0"),
];
unsafe extern "system" fn offline_scale(_: *mut Env, _: Handle, _: Handle) -> f32 { 1.0 }
unsafe extern "system" fn offline_result(_: *mut Env, _: Handle, method: Handle, args: Handle) -> i64 {
    if method == EOS_METHODS[8].0.as_ptr() as Handle {
        let args = play::Args::List(args);
        return i64::from(keychain::set(args.get(0) as Handle, args.get(1) as Handle));
    }
    // The bundled verifyPlatformsOptions returns true after setting the
    // client ID on the auth activity. No auth activity runs in this probe.
    i64::from(method == EOS_METHODS[6].0.as_ptr() as Handle)
}
unsafe extern "system" fn offline_void(_: *mut Env, _: Handle, _: Handle) {}
unsafe extern "system" fn diag_method(_: *mut Env, class: Handle, name: *const c_char, sig: *const c_char) -> Handle {
    if threads::probe_enabled() {
        if let Some(method) = input::method(class, name, sig).or_else(|| trust::method(name, sig))
            .or_else(|| softinput::method(name, sig)).or_else(|| clipboard::method(name, sig)).or_else(|| audio::method(class, name, sig)).or_else(|| play::method(class, name)) { return method; }
        // Keep guest writes in the per-run tmpfs, away from /fixture.
        if (equals(name,b"getCacheDir\0") || equals(name,b"getFilesDir\0"))
            && equals(sig,b"()Ljava/io/File;\0") { return tag(18); }
        if (equals(name,b"getAbsolutePath\0") || equals(name,b"getPath\0") || equals(name,b"getCanonicalPath\0"))
            && equals(sig,b"()Ljava/lang/String;\0") { return tag(19); }
        if diag_class(class) && [b"com/epicgames/mobile/eossdk/EOSOverlayWebviewDisplaySettings\0".as_slice(),
            b"android/graphics/Rect\0", b"java/util/List\0", b"java/util/ArrayList\0"].iter().any(|n| equals(class.cast(),n)) {
            let members: &[(&[u8], &[u8])] = &[
                (b"<init>\0",b"()V\0"), (b"size\0",b"()I\0"), (b"get\0",b"(I)Ljava/lang/Object;\0"),
                (b"addAdditionalHitBoxes\0",b"(IIII)V\0"), (b"setHitBox\0",b"(IIII)V\0"),
                (b"HitBox\0",b"Landroid/graphics/Rect;\0"), (b"AdditionalHitBoxes\0",b"Ljava/util/List;\0"),
                (b"ZIndex\0",b"I\0"), (b"left\0",b"I\0"), (b"right\0",b"I\0"), (b"top\0",b"I\0"), (b"bottom\0",b"I\0"),
                (b"bEnableExclusiveInputMode\0",b"Z\0"), (b"bHasCloseButton\0",b"Z\0"),
                (b"bHasDarkenedBackground\0",b"Z\0"), (b"bHitBox\0",b"Z\0"),
                (b"bIsVisible\0",b"Z\0"), (b"bUseSafeArea\0",b"Z\0"),
            ];
            for &(n,s) in members {
                if equals(name,n) && equals(sig,s) { return n.as_ptr() as Handle; }
            }
        }
        if equals(name,b"<init>\0") && equals(sig,b"([BLjava/lang/String;)V\0") {
            return ptr::addr_of!(NEW_STRING) as Handle;
        }
        if equals(name,b"getBytes\0") && equals(sig,b"(Ljava/lang/String;)[B\0") {
            return ptr::addr_of!(GET_BYTES) as Handle;
        }
        if equals(name,b"getAssetPackState\0")
            && equals(sig,b"(Ljava/lang/String;Lcom/unity3d/player/IAssetPackManagerStatusQueryCallback;)V\0") {
            return ptr::addr_of!(PACK_STATE) as Handle;
        }
        for &(n,s) in EOS_METHODS.iter().chain(EOS_FIELDS) {
            if equals(name,n) && equals(sig,s) { return n.as_ptr() as Handle; }
        }
    }
    if equals(name,b"getApplicationInfo\0") && equals(sig,b"()Landroid/content/pm/ApplicationInfo;\0") { return tag(11); }
    if equals(name,b"splitPublicSourceDirs\0") && equals(sig,b"[Ljava/lang/String;\0") { return tag(12); }
    if equals(name,b"newInterfaceProxy\0"){return tag(0);}
    if FRAME_STAGE==1 {
        if equals(name,b"sendToTarget\0"){return tag(4);}
        if equals(name,b"obtainMessage\0") || equals(name,b"getLooper\0") || equals(name,b"<init>\0"){return tag(3);}
    }
    diag_text(name);
    diag_text(sig);
    if FRAME_STAGE >= 2 && equals(name,b"postFrameCallback\0") && equals(sig,b"(Landroid/view/Choreographer$FrameCallback;)V\0") {
        return ptr::addr_of!(POST_FRAME) as Handle;
    }
    if FRAME_STAGE >= 2 && equals(name,b"longValue\0") && equals(sig,b"()J\0") {
        return ptr::addr_of!(LONG_VALUE) as Handle;
    }
    if equals(name,b"getInstance\0") && equals(sig,b"()Landroid/view/Choreographer;\0") { return tag(3); }
    if equals(name,b"doFrame\0") && equals(sig,b"(J)V\0") { return tag(5); }
    if equals(name,b"handleMessage\0") && equals(sig,b"(Landroid/os/Message;)Z\0") { return tag(4); }
    if equals(name,b"toString\0") && equals(sig,b"()Ljava/lang/String;\0") && FRAME_STAGE>=2 { return tag(10); }
    if equals(sig,b"Ljava/lang/String;\0") && [b"MANUFACTURER\0".as_slice(),b"MODEL\0",b"DEVICE\0",b"BRAND\0",b"HARDWARE\0"].iter().any(|s| equals(name,s)) { return DIAG_LITERALS[9].as_ptr() as Handle; }
    if equals(name,b"getClass\0") && equals(sig,b"()Ljava/lang/Class;\0") { return DIAG_CLASSES[3].as_ptr() as Handle; }
    if equals(name,b"findLibrary\0") && equals(sig,b"(Ljava/lang/String;)Ljava/lang/String;\0") { return DIAG_LITERALS[8].as_ptr() as Handle; }
    if equals(name,b"getPackageName\0") && equals(sig,b"()Ljava/lang/String;\0") { return DIAG_LITERALS[5].as_ptr() as Handle; }
    if equals(name,b"getPackageCodePath\0") && equals(sig,b"()Ljava/lang/String;\0") { return DIAG_LITERALS[2].as_ptr() as Handle; }
    if equals(name,b"forName\0") && equals(sig,b"(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;\0") { return DIAG_CLASSES[2].as_ptr() as Handle; }
    if equals(name,b"getClassLoader\0") && equals(sig,b"()Ljava/lang/ClassLoader;\0") { return DIAG_CLASSES[0].as_ptr() as Handle; }
    if equals(name,b"loadClass\0") && equals(sig,b"(Ljava/lang/String;)Ljava/lang/Class;\0") { return DIAG_CLASSES[1].as_ptr() as Handle; }
    null_mut()
}
/// C# code calls through jvalue arrays; only the Play Games bridge needs them.
unsafe extern "system" fn call_object_values(env: *mut Env, object: Handle, method: Handle, args: *const core::ffi::c_void) -> Handle {
    if !threads::probe_enabled() { return reflection::call_object(env, object, method, args); }
    if let Some(value) = trust::call(object, method).or_else(|| play::call(object, method, play::Args::Values(args))) { return value; }
    if owner_state(env).is_some_and(|s| reflection::active(s)) { return reflection::call_object(env, object, method, args); }
    // The remaining answers ignore arguments, whose layout differs here.
    diag_call(env, object, method, null_mut())
}
unsafe extern "system" fn call_int_values(_: *mut Env, object: Handle, method: Handle, _: *const core::ffi::c_void) -> i32 {
    play::call_int(object, method).unwrap_or(0)
}
unsafe extern "system" fn call_void_values(_: *mut Env, object: Handle, method: Handle, args: *const core::ffi::c_void) {
    play::call_void(object, method, play::Args::Values(args));
}
unsafe extern "system" fn new_object_values(_: *mut Env, class: Handle, method: Handle, _: *const core::ffi::c_void) -> Handle {
    play::create(class, method).unwrap_or(null_mut())
}
unsafe extern "system" fn diag_call(_: *mut Env, object: Handle, method: Handle, args: Handle) -> Handle {
    if let Some(value) = trust::call(object, method).or_else(|| play::call(object, method, play::Args::List(args))) { return value; }
    if method == EOS_METHODS[7].0.as_ptr() as Handle { return keychain::get(play::Args::List(args).get(0) as Handle); }
    if method == ptr::addr_of!(NEW_STRING) as Handle { return string_from_bytes(args); }
    // Interned strings are immutable ASCII, so the same storage also serves
    // as the encoded array. Nothing is allocated for each conversion.
    if method == ptr::addr_of!(GET_BYTES) as Handle {
        return if literal(object) { object } else { null_mut() };
    }
    if let Some(copy) = input::copied(method, args) { return copy; }
    if let Some(text) = clipboard::get(method) { return text; }
    if method == tag(18) || method == tag(19) { return method; }
    if method==EOS_METHODS[1].0.as_ptr() as Handle {return intern_ascii(b"15\0".as_ptr().cast()).unwrap_or(null_mut());}
    if method==EOS_METHODS[2].0.as_ptr() as Handle {return intern_ascii(b"\0".as_ptr().cast()).unwrap_or(null_mut());}
    if method == tag(11) { return tag(11); }
    if method==tag(3) {return tag(3);}
    if method==tag(0) && FRAME_STAGE==1 && !args.is_null() {
        #[repr(C)] struct Va { stack:*const i64, top:*const u8, fp:*const u8, offset:i32, v:i32 }
        let a=&*args.cast::<Va>();
        PROXY=if a.offset<0 {*a.top.offset(a.offset as isize).cast::<i64>()}else{*a.stack};
        diag_text(b"probe: frame proxy\0".as_ptr().cast());
        return tag(0);
    }
    if method == tag(10) { diag_text(b"probe Method.toString\0".as_ptr().cast()); return method; }
    if method == tag(5) { diag_text(app::package().cast()); return app::package(); }
    if method == tag(8) {
        #[repr(C)] struct Va { stack:*const Handle, top:*const u8, fp:*const u8, offset:i32, v:i32 }
        let Some(a)=args.cast::<Va>().as_ref() else {return null_mut()};
        let name=if a.offset<0 {*a.top.offset(a.offset as isize).cast::<Handle>()}else{*a.stack};
        let path=if literal(name) {patch::library(name.cast()).unwrap_or(null_mut())} else {method};
        diag_text(path.cast());
        return path;
    }
    if method == DIAG_LITERALS[2].as_ptr() as Handle {
        diag_text(b"probe package path\0".as_ptr().cast());
        return method;
    }
    if method == DIAG_CLASSES[3].as_ptr() as Handle { diag_text(b"probe getClass\0".as_ptr().cast()); return DIAG_CLASSES[1].as_ptr() as Handle; }
    if method == DIAG_CLASSES[0].as_ptr() as Handle {
        diag_text(b"probe getClassLoader\0".as_ptr().cast());
        return DIAG_CLASSES[0].as_ptr() as Handle;
    }
    diag_text(b"unsupported object callback\0".as_ptr().cast());
    null_mut()
}
unsafe extern "system" fn probe_instance(env: *mut Env, obj: Handle, class: Handle) -> u8 {
    if obj.is_null() { return 1; }
    let Some(s) = owner_state(env) else { return 0; };
    if !diag_class(class) { return 0; }
    if let Some(name) = input::class(obj) {
        return u8::from(equals(class.cast(), name) || equals(class.cast(), b"android/view/InputEvent\0"));
    }
    if let Some(matched) = trust::instance(obj, class) { return u8::from(matched); }
    if play::object(obj) { return u8::from(play::class(obj) == Some(class) || equals(class.cast(), b"java/lang/Object\0")); }
    diag_text(class.cast());
    let matched = s.argument_live && s.packet.kind == g::REF_ASSET
        && obj == ptr::addr_of_mut!(s.argument_tokens[s.call]).cast()
        && (equals(class.cast(), b"android/app/Activity\0") || equals(class.cast(), b"android/content/Context\0"));
    if matched { diag_text(b"activity matched\0".as_ptr().cast()); }
    matched as u8
}
static DIAG_LITERALS: &[&[u8]] = &[b"bin/Data/boot.config\0", b"UTF-8\0", b"/base.apk\0", b"UnityDataAssetPack\0", b"UnityStreamingAssetsPack\0", b"package-name\0", b"unused-6\0", b"unused-7\0", b"/fixture/libil2cpp.so\0", b"DroidBridge\0", b"public abstract boolean android.os.Handler$Callback.handleMessage(android.os.Message)\0", b"app-info\0", b"split-field\0", b"split-paths\0", b"unused-14\0", b"unused-15\0", b"EOSSDK\0", b"/fixture/libEOSSDK.so\0", b"cache-directory\0", b"/tmp\0"];
unsafe fn intern_ascii(p: *const c_char) -> Option<Handle> { pool::intern(p) }
fn eos_enum(h: Handle) -> bool {
    EOS_FIELDS.iter().any(|(n,_)| n.as_ptr() as Handle == h)
}
unsafe extern "system" fn build_field(_: *mut Env, _: Handle, field: Handle) -> Handle {
    if eos_enum(field) {return field;}
    if let Some(object) = play::field(field) { return object; }
    if field == DIAG_LITERALS[9].as_ptr() as Handle { return field; }
    null_mut()
}
static mut BYTE_COPY: [i8; g::MAX_ARRAY_VALUES] = [0; g::MAX_ARRAY_VALUES];
unsafe extern "system" fn probe_bytes(env: *mut Env, h: Handle, copy: *mut u8) -> *mut i8 {
    if arrays::extra(h).is_some() {if !copy.is_null(){*copy=0;} return h.cast();}
    let Some(s) = owner_state(env) else {return null_mut()};
    let a = &mut s.arrays;
    if !a.live || a.output_kind != g::REF_BYTE_ARRAY || ptr::addr_of_mut!(a.output_token[s.call]).cast() != h {return null_mut();}
    for i in 0..a.output_len { BYTE_COPY[i] = a.output[i] as i8; }
    if !copy.is_null() { *copy=1; }
    ptr::addr_of_mut!(BYTE_COPY).cast()
}
unsafe extern "system" fn release_bytes(env: *mut Env, h: Handle, p: *mut i8, mode: i32) {
    let Some(s) = owner_state(env) else {return};
    let a = &mut s.arrays;
    if p != ptr::addr_of_mut!(BYTE_COPY).cast() || !a.live || a.output_kind != g::REF_BYTE_ARRAY || ptr::addr_of_mut!(a.output_token[s.call]).cast() != h {return;}
    if mode == 0 || mode == 1 { for i in 0..a.output_len { a.output[i] = BYTE_COPY[i] as i32; } }
}
unsafe extern "system" fn probe_unregister(_: *mut Env, class: Handle) -> i32 {
    if diag_class(class) && equals(class.cast(),b"org/fmod/FMODAudioDevice\0") {
        diag_text(b"probe: FMOD cleanup\0".as_ptr().cast());
        return 0;
    }
    -1
}
fn literal(h: Handle) -> bool {
    DIAG_LITERALS.iter().any(|v| v.as_ptr() as Handle == h)
        || pool::contains(h)
}
unsafe extern "system" fn probe_object_array(_: *mut Env, len: i32, class: Handle, _: Handle) -> Handle {
    // Only the initial proxy interface list starts Choreographer setup.
    // A later String[] (e.g. EOS overlay domains) must not stop vsync.
    if len == 2 && diag_class(class) {
        if FRAME_STAGE == 0 && equals(class.cast(), b"java/lang/Class\0") {
            FRAME_STAGE = 1;
        }
        return tag(3);
    }
    diag_text(b"NewObjectArray unavailable\0".as_ptr().cast());
    if len == 1 && diag_class(class) { diag_text(b"single class element\0".as_ptr().cast()); }
    null_mut()
}
unsafe extern "system" fn probe_super(_: *mut Env, class: Handle) -> Handle {
    diag_text(b"probe superclass\0".as_ptr().cast());
    let Some(name) = DIAG_CLASSES.iter().find(|n| n.as_ptr() as Handle == class) else {return null_mut()};
    diag_text(name.as_ptr().cast());
    let parent: &[u8] = match *name {
        b"com/unity3d/player/UnityPlayer\0" => b"android/widget/FrameLayout\0",
        b"android/widget/FrameLayout\0" => b"android/view/ViewGroup\0",
        b"android/view/ViewGroup\0" => b"android/view/View\0",
        b"android/view/View\0" => b"java/lang/Object\0",
        _ => return null_mut(),
    };
    DIAG_CLASSES.iter().find(|n| **n == parent).map_or(null_mut(), |n| n.as_ptr() as Handle)
}
fn diag_class(h: Handle) -> bool {
    DIAG_CLASSES.iter().any(|n| n.as_ptr() as Handle == h)
}
unsafe extern "system" fn find_class(env: *mut Env, name: *const c_char) -> Handle {
    let Some(state) = owner_state(env) else { return null_mut(); };
    if state.ready {
        diag_text(name);
        for &n in DIAG_CLASSES { if equals(name,n) { return n.as_ptr() as Handle; } }
    }
    if state.ready {
        diag_text(b"probe: unavailable class\0".as_ptr().cast());
        return null_mut();
    }
    for owner in 0..state.plan.class_count {
        let class = &state.plan.classes[owner];
        if equals(name, &class.name[..=class.len]) && !state.startup_live[owner] {
            state.startup_live[owner] = true;
            return ptr::addr_of_mut!(state.class_tokens[owner]).cast();
        }
    }
    // No fabricated class references or ignored unsupported lookups.
    { let msg = b"failure 169\n"; unsafe { super::write(2, msg.as_ptr(), msg.len()); } state.failed = true; }
    null_mut()
}

unsafe fn class_owner(state: &mut State, class: Handle) -> Option<usize> {
    (0..state.plan.class_count).find(|&owner| state.startup_live[owner]
        && ptr::addr_of_mut!(state.class_tokens[owner]).cast() == class)
}

unsafe fn try_register(state: &mut State, class: Handle, methods: *const NativeMethod, count: i32) -> Option<()> {
    if state.ready || state.failed || methods.is_null() || count <= 0 || count as usize > state.plan.method_count {
        return None;
    }
    let owner = class_owner(state, class)?;
    let mut candidate = state.native;
    for n in 0..count as usize {
        let native = &*methods.add(n);
        if native.function.is_null() { return None; }
        let id = (0..state.plan.method_count).find(|&i| {
            let entry = &state.plan.methods[i];
            let mut descriptor = [0; g::MAX_DESCRIPTOR];
            entry.owner == owner && equals(native.name, &entry.name[..=entry.len])
                && entry.descriptor(&state.plan, &mut descriptor).is_some_and(|d| equals(native.signature, d))
        })?;
        if !candidate[id].is_null() { return None; }
        candidate[id] = native.function;
    }
    state.native = candidate;
    Some(())
}

unsafe extern "system" fn register(
    env: *mut Env, class: Handle, methods: *const NativeMethod, count: i32,
) -> i32 {
    let Some(state) = owner_state(env) else { return -1; };
    if state.ready && diag_class(class) && !methods.is_null() && (1..=128).contains(&count) {
        for i in 0..count as usize {
            let m = &*methods.add(i);
            if equals(class.cast(),b"bitter/jnibridge/JNIBridge\0") && equals(m.name,b"invoke\0") && equals(m.signature,b"(JLjava/lang/Class;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;\0") {INVOKE=m.function;}
            if equals(class.cast(),b"com/unity3d/player/UnityPlayer\0") && equals(m.name,b"nativeInjectEvent\0")
                && equals(m.signature,b"(Landroid/view/InputEvent;I)Z\0") {input::capture(m.function);}
            audio::capture(class,m.name,m.function);
            if equals(class.cast(),b"com/unity3d/player/UnityPlayer\0") {softinput::capture(m.name,m.signature,m.function);}
            if equals(class.cast(),b"com/unity3d/player/UnityCoreAssetPacksStatusCallbacks\0") && equals(m.name,b"nativeStatusQueryResult\0")
                && equals(m.signature,b"(Ljava/lang/String;II)V\0") {PACK_RESULT=m.function;}
            if equals(class.cast(),b"com/unity3d/player/ReflectionHelper\0") && equals(m.name,b"nativeProxyInvoke\0")
                && equals(m.signature,b"(JLjava/lang/String;[Ljava/lang/Object;)Ljava/lang/Object;\0") {play::capture(m.function);}
            diag_text(m.name);
            diag_text(m.signature);
            for id in 0..state.plan.method_count {
                let entry = &state.plan.methods[id];
                let owner = &state.plan.classes[entry.owner];
                    if matches!(entry.signature, 0 | 3 | 4 | 12 | 37) && equals(class.cast(), &owner.name[..=owner.len])
                        && equals(m.name, &entry.name[..=entry.len]) && equals(m.signature, g::SIGNATURES[entry.signature])
                    && !m.function.is_null() && state.native[id].is_null() {
                    state.native[id] = m.function;
                }
            }
            if equals(class.cast(), b"com/unity3d/player/UnityPlayer\0") && equals(m.name,b"initJni\0")
                && equals(m.signature,b"(Landroid/content/Context;)V\0") && !m.function.is_null() {
                for id in 0..state.plan.method_count {
                    let entry = &state.plan.methods[id];
                    if entry.signature == 35 && equals(m.name, &entry.name[..=entry.len]) {
                        state.native[id] = m.function;
                        diag_text(b"bound initJni\0".as_ptr().cast());
                    }
                }
            }
        }
        return 0;
    }
    if try_register(state, class, methods, count).is_some() { 0 }
    else { { let msg = b"failure 223\n"; unsafe { super::write(2, msg.as_ptr(), msg.len()); } state.failed = true; } -1 }
}

/// Class identity is grounded by the host's exact class checks, never by
/// an address from the JVM. Instance and argument local tokens are separate
/// even when they denote the same real Java object.
unsafe fn identity(state: &mut State, reference: Handle) -> Option<(u8, usize)> {
    if reference.is_null() { return Some((0, 0)); }
    if !state.ready { return class_owner(state, reference).map(|owner| (2, owner)); }
    let method = state.plan.methods[state.active_method?];
    if state.receiver_live && reference == ptr::addr_of_mut!(state.receiver_tokens[state.call]).cast() {
        return Some(if method.is_static { (2, method.owner) } else { (1, 0) });
    }
    if state.argument_live && reference == ptr::addr_of_mut!(state.argument_tokens[state.call]).cast() {
        return Some((1, if state.packet.alias { 0 } else { 1 }));
    }
    if state.second.live && reference == ptr::addr_of_mut!(state.second.token[state.call]).cast() {
        return Some((1, if state.second.header.alias { 1 } else { 4 }));
    }
    if state.second.class_live && reference == ptr::addr_of_mut!(state.second.class_token[state.call]).cast() {
        return Some((2, g::NO_OWNER));
    }
    if state.class_live && reference == ptr::addr_of_mut!(state.local_class_tokens[state.call]).cast() {
        return Some((2, method.owner));
    }
    if state.strings.live && reference == ptr::addr_of_mut!(state.strings.token[state.call]).cast() {
        return Some((1, 3));
    }
    if state.strings.class_live && reference == ptr::addr_of_mut!(state.strings.class_token[state.call]).cast() {
        return Some((2, g::NO_OWNER));
    }
    if state.arrays.live && reference == ptr::addr_of_mut!(state.arrays.output_token[state.call]).cast() {
        return Some((1, 2));
    }
    if state.arrays.class_live && reference == ptr::addr_of_mut!(state.arrays.output_class_token[state.call]).cast() {
        return Some((2, g::NO_OWNER + if state.arrays.output_kind == g::REF_BYTE_ARRAY { 2 } else { 3 }));
    }
    if state.argument_class_live && reference == ptr::addr_of_mut!(state.argument_class_tokens[state.call]).cast() {
        return Some((2, match state.packet.kind {
            g::REF_STRING => g::NO_OWNER,
            g::REF_SURFACE => g::NO_OWNER + 1,
            g::REF_BYTE_ARRAY => g::NO_OWNER + 2,
            g::REF_INT_ARRAY => g::NO_OWNER + 3,
            g::REF_ASSET => g::NO_OWNER + 4,
            _ => state.packet.owner,
        }));
    }
    None
}

unsafe extern "system" fn same_object(env: *mut Env, a: Handle, b: Handle) -> u8 {
    let Some(state) = owner_state(env) else { return 0; };
    if reflection::active(state) { return reflection::same(state, a, b); }
    match (identity(state, a), identity(state, b)) {
        (Some(a), Some(b)) => u8::from(a == b),
        _ if FRAME_STAGE >= 2 => u8::from(a == b),
        _ => { { let msg = b"failure 278\n"; unsafe { super::write(2, msg.as_ptr(), msg.len()); } state.failed = true; } 0 },
    }
}

unsafe extern "system" fn object_class(env: *mut Env, object: Handle) -> Handle {
    if object == tag(18) {return find_class(env,b"java/io/File\0".as_ptr().cast());}
    if let Some(name) = input::class(object) { return find_class(env,name.as_ptr().cast()); }
    if let Some(class) = play::class(object) { return class; }
    let Some(state) = owner_state(env) else { return null_mut(); };
    if diag_class(object) || matches!(identity(state, object), Some((2, _))) {
        diag_text(b"class of diagnostic class\0".as_ptr().cast());
        return DIAG_CLASSES[1].as_ptr() as Handle;
    }
    if reflection::active(state) { return reflection::class(state, object); }
    let Some(method) = state.active_method else { { let msg = b"failure 289\n"; unsafe { super::write(2, msg.as_ptr(), msg.len()); } state.failed = true; } return null_mut(); };
    if !state.plan.methods[method].is_static && state.receiver_live && !state.class_live
        && object == ptr::addr_of_mut!(state.receiver_tokens[state.call]).cast() {
        state.class_live = true;
        return ptr::addr_of_mut!(state.local_class_tokens[state.call]).cast();
    }
    if state.second.live && !state.second.class_live
        && object == ptr::addr_of_mut!(state.second.token[state.call]).cast() {
        state.second.class_live = true;
        return ptr::addr_of_mut!(state.second.class_token[state.call]).cast();
    }
    if state.strings.live && !state.strings.class_live
        && object == ptr::addr_of_mut!(state.strings.token[state.call]).cast() {
        state.strings.class_live = true;
        return ptr::addr_of_mut!(state.strings.class_token[state.call]).cast();
    }
    if state.arrays.live && !state.arrays.class_live
        && object == ptr::addr_of_mut!(state.arrays.output_token[state.call]).cast() {
        state.arrays.class_live = true;
        return ptr::addr_of_mut!(state.arrays.output_class_token[state.call]).cast();
    }
    if state.argument_live && !state.argument_class_live
        && object == ptr::addr_of_mut!(state.argument_tokens[state.call]).cast() {
        state.argument_class_live = true;
        return ptr::addr_of_mut!(state.argument_class_tokens[state.call]).cast();
    }
    if state.receiver_tokens[..ISSUED].iter().any(|p| core::ptr::eq(p as *const _ as *const _, object.cast_const())) {
        diag_text(b"probe: previous player receiver\0".as_ptr().cast());
        return DIAG_CLASSES.iter().find(|n| **n == b"com/unity3d/player/UnityPlayer\0").map_or(null_mut(), |n| n.as_ptr() as Handle);
    }
    diag_text(b"probe: unavailable object class\0".as_ptr().cast());
    null_mut()
}

unsafe extern "system" fn delete_local(env: *mut Env, reference: Handle) {
    if arrays::extra(reference).is_some() {arrays::release_local(reference); return;}
    if diag_class(reference) || literal(reference) || eos_enum(reference) || input::event(reference) || probe_object(reference) { return; }
    let Some(state) = owner_state(env) else { return; };
    if reference.is_null() { return; }
    if reflection::active(state) { return reflection::delete(state, reference); }
    if !state.ready {
        if let Some(owner) = class_owner(state, reference) { state.startup_live[owner] = false; }
        else { { let msg = b"failure 326\n"; unsafe { super::write(2, msg.as_ptr(), msg.len()); } state.failed = true; } }
        return;
    }
    if state.active_method.is_some() {
        if state.class_live && reference == ptr::addr_of_mut!(state.local_class_tokens[state.call]).cast() {
            state.class_live = false; return;
        }
        if state.second.class_live && reference == ptr::addr_of_mut!(state.second.class_token[state.call]).cast() {
            state.second.class_live = false; return;
        }
        if state.second.live && reference == ptr::addr_of_mut!(state.second.token[state.call]).cast()
            && !state.second.chars_borrowed && !state.second.utf_borrowed {
            state.second.live = false; return;
        }
        if state.strings.class_live && reference == ptr::addr_of_mut!(state.strings.class_token[state.call]).cast() {
            state.strings.class_live = false; return;
        }
        if state.strings.live && reference == ptr::addr_of_mut!(state.strings.token[state.call]).cast()
            && !state.strings.chars_borrowed && !state.strings.utf_borrowed {
            state.strings.live = false; return;
        }
        if state.arrays.class_live && reference == ptr::addr_of_mut!(state.arrays.output_class_token[state.call]).cast() {
            state.arrays.class_live = false; return;
        }
        if state.arrays.live && reference == ptr::addr_of_mut!(state.arrays.output_token[state.call]).cast() {
            state.arrays.live = false; return;
        }
        if state.argument_class_live && reference == ptr::addr_of_mut!(state.argument_class_tokens[state.call]).cast() {
            state.argument_class_live = false; return;
        }
        if state.receiver_live && reference == ptr::addr_of_mut!(state.receiver_tokens[state.call]).cast() {
            state.receiver_live = false; return;
        }
        if state.argument_live && reference == ptr::addr_of_mut!(state.argument_tokens[state.call]).cast()
            && !state.chars_borrowed && !state.utf_borrowed {
            state.argument_live = false; return;
        }
    }
    { let msg = b"failure 364\n"; unsafe { super::write(2, msg.as_ptr(), msg.len()); } state.failed = true; }
}

#[derive(Clone, Copy)]
enum StringLocation { First, Second, Created }
/// A stale/foreign/null token is a fatal refusal.
unsafe fn string_location(state: &mut State, string: Handle) -> Option<StringLocation> {
    if state.active_method.is_some() {
        if state.packet.kind == g::REF_STRING && state.argument_live
            && string == ptr::addr_of_mut!(state.argument_tokens[state.call]).cast() { return Some(StringLocation::First); }
        if state.second.live && string == ptr::addr_of_mut!(state.second.token[state.call]).cast() { return Some(StringLocation::Second); }
        if state.strings.live && string == ptr::addr_of_mut!(state.strings.token[state.call]).cast() { return Some(StringLocation::Created); }
    }
    unsafe { super::write(2, b"DDB JNI String argument refused: stale or wrong local reference\n".as_ptr(), b"DDB JNI String argument refused: stale or wrong local reference\n".len()); }
    { let msg = b"failure 378\n"; unsafe { super::write(2, msg.as_ptr(), msg.len()); } state.failed = true; }
    None
}

unsafe extern "system" fn string_length(env: *mut Env, string: Handle) -> i32 {
    if literal(string) {
        let Some((units, count)) = pool::units(string) else { return 0; };
        pool::drop_units(units);
        return count as i32;
    }
    let Some(state) = owner_state(env) else { return -1; };
    match string_location(state, string) {
        Some(StringLocation::First) => state.packet.utf16 as i32, Some(StringLocation::Second) => state.second.header.utf16 as i32, Some(StringLocation::Created) => state.strings.unit_len as i32, None => -1,
    }
}
unsafe extern "system" fn string_utf_length(env: *mut Env, string: Handle) -> i32 {
    if literal(string) { return core::ffi::CStr::from_ptr(string.cast()).to_bytes().len() as i32; }
    let Some(state) = owner_state(env) else { return -1; };
    match string_location(state, string) {
        Some(StringLocation::First) => state.packet.utf8 as i32, Some(StringLocation::Second) => state.second.header.utf8 as i32, Some(StringLocation::Created) => state.strings.byte_len as i32, None => -1,
    }
}
unsafe extern "system" fn string_chars(env: *mut Env, string: Handle, copy: *mut u8) -> *const u16 {
    if literal(string) {
        if !copy.is_null() { copy.write(1); }
        return pool::units(string).map_or(ptr::null(), |(units, _)| units);
    }
    let Some(state) = owner_state(env) else { return ptr::null(); };
    let (borrowed, chars) = match string_location(state, string) {
        Some(StringLocation::First) => (&mut state.chars_borrowed, state.utf16.as_ptr()),
        Some(StringLocation::Second) => (&mut state.second.chars_borrowed, state.second.units.as_ptr()),
        Some(StringLocation::Created) => (&mut state.strings.chars_borrowed, state.strings.units.as_ptr()),
        None => return ptr::null(),
    };
    if *borrowed { { let msg = b"failure 402\n"; unsafe { super::write(2, msg.as_ptr(), msg.len()); } state.failed = true; } return ptr::null(); }
    *borrowed = true;
    if !copy.is_null() { copy.write(1); }
    chars
}
unsafe extern "system" fn string_utf_chars(env: *mut Env, string: Handle, copy: *mut u8) -> *const c_char {
    if literal(string) { if !copy.is_null() { *copy=0; } return string.cast(); }
    let Some(state) = owner_state(env) else { return ptr::null(); };
    let (borrowed, chars) = match string_location(state, string) {
        Some(StringLocation::First) => (&mut state.utf_borrowed, state.utf8.as_ptr()),
        Some(StringLocation::Second) => (&mut state.second.utf_borrowed, state.second.bytes.as_ptr()),
        Some(StringLocation::Created) => (&mut state.strings.utf_borrowed, state.strings.bytes.as_ptr()),
        None => return ptr::null(),
    };
    if *borrowed { { let msg = b"failure 415\n"; unsafe { super::write(2, msg.as_ptr(), msg.len()); } state.failed = true; } return ptr::null(); }
    *borrowed = true;
    if !copy.is_null() { copy.write(1); }
    chars.cast()
}
unsafe extern "system" fn release_chars(env: *mut Env, string: Handle, chars: *const u16) {
    if literal(string) { return pool::drop_units(chars); }
    let Some(state) = owner_state(env) else { return; };
    let (borrowed, expected) = match string_location(state, string) {
        Some(StringLocation::First) => (&mut state.chars_borrowed, state.utf16.as_ptr()),
        Some(StringLocation::Second) => (&mut state.second.chars_borrowed, state.second.units.as_ptr()),
        Some(StringLocation::Created) => (&mut state.strings.chars_borrowed, state.strings.units.as_ptr()),
        None => return,
    };
    if !*borrowed || chars != expected { string_release_failure(state); return; }
    *borrowed = false;
}
unsafe extern "system" fn release_utf_chars(env: *mut Env, string: Handle, chars: *const c_char) {
    if literal(string) { return; }
    let Some(state) = owner_state(env) else { return; };
    let (borrowed, expected) = match string_location(state, string) {
        Some(StringLocation::First) => (&mut state.utf_borrowed, state.utf8.as_ptr()),
        Some(StringLocation::Second) => (&mut state.second.utf_borrowed, state.second.bytes.as_ptr()),
        Some(StringLocation::Created) => (&mut state.strings.utf_borrowed, state.strings.bytes.as_ptr()),
        None => return,
    };
    if !*borrowed || chars != expected.cast() { string_release_failure(state); return; }
    *borrowed = false;
}

fn string_release_failure(state: &mut State) {
    let message = b"DDB JNI String release refused: wrong reference or borrowed pointer\n";
    unsafe { super::write(2, message.as_ptr(), message.len()); }
    { let msg = b"failure 446\n"; unsafe { super::write(2, msg.as_ptr(), msg.len()); } state.failed = true; }
}

fn string_payload(units: &mut [u16; g::MAX_UTF16], bytes: &mut [u8; g::MAX_UTF8+1], unit_len: usize, byte_len: usize) -> Option<()> {
    let mut hex = [0u8; g::MAX_HEX + 1];
    let len = read_name(&mut hex)?;
    if len != unit_len * 4 { return None; }
    for (i, pair) in hex[..len].chunks_exact(4).enumerate() {
        units[i] = (u16::from(g::hex_byte(&pair[..2])?) << 8) | u16::from(g::hex_byte(&pair[2..])?);
    }
    let len = read_name(&mut hex)?;
    if len != byte_len * 2 { return None; }
    for (i, pair) in hex[..len].chunks_exact(2).enumerate() {
        bytes[i] = g::hex_byte(pair)?;
    }
    bytes[byte_len] = 0;
    g::representations_match(&units[..unit_len], &bytes[..byte_len]).then_some(())
}

fn write_result(value: i64) -> bool {
    let mut digits = [0u8; 21];
    let mut pos = 20;
    digits[pos] = b'\n';
    let mut magnitude = value.unsigned_abs();
    loop {
        pos -= 1;
        digits[pos] = b'0' + (magnitude % 10) as u8;
        magnitude /= 10;
        if magnitude == 0 { break; }
    }
    if value < 0 { pos -= 1; digits[pos] = b'-'; }
    emit(b"GENERAL_RESULT ") && emit(&digits[pos..])
}

/// The type of every invocation is selected from the same validated
/// descriptor as registration and comes from the actual ARM64 callback.
unsafe fn call(function: Handle, env: *mut Env, receiver: Handle, signature: usize, packet: g::Call, reference: Handle, second: Handle) -> Option<i64> {
    let [value, b, c] = packet.args;
    if signature >= 16 {
        match signature {
            16 | 21 | g::APP_REF_VOID => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle)>(function)(env, receiver, reference),
            39 | g::APP_REF_BOOL => return Some(i64::from(core::mem::transmute::<Handle,
                unsafe extern "system" fn(*mut Env, Handle, Handle) -> u8>(function)(env, receiver, reference))),
            17 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i32, Handle, i64)>(function)(env, receiver, value as i32, reference, b),
            18 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i32, i32)>(function)(env, receiver, value as i32, b as i32),
            19 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i64, i64)>(function)(env, receiver, value, b),
            40 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i32, i32, i32, i32)>(function)(env, receiver, value as i32, b as i32, c as i32, packet.fourth? as i32),
            41 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i64, i64, i64, i64)>(function)(env, receiver, value, b, c, packet.fourth?),
            20 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i64, i64, u8)>(function)(env, receiver, value, b, c as u8),
            32 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i64, i64, i64, Handle)>(function)(env, receiver, value, b, c, reference),
            33 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i64, i64, Handle)>(function)(env, receiver, value, b, reference),
            34 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i32, Handle, Handle, i64)>(function)(env, receiver, value as i32, reference, second, b),
            35 | 36 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle)>(function)(env, receiver, reference),
            37 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i32, Handle)>(function)(env, receiver, packet.surface_int?, reference),
            38 => return Some(i64::from(core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, i32, Handle) -> u8>(function)(env, receiver, packet.surface_int?, reference))),
            22 | 29 => return Some(i64::from(core::mem::transmute::<Handle,
                unsafe extern "system" fn(*mut Env, Handle, Handle) -> i32>(function)(env, receiver, reference))),
            _ => return None,
        }
        return Some(0);
    }
    macro_rules! dispatch {
        ($($types:ty),* ; $($args:expr),*) => {{
            match signature % 4 {
                0 => { core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle $(, $types)*)>(function)(env, receiver $(, $args)*); 0 },
                1 => i64::from(core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle $(, $types)*) -> i32>(function)(env, receiver $(, $args)*)),
                2 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle $(, $types)*) -> i64>(function)(env, receiver $(, $args)*),
                3 => i64::from(core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle $(, $types)*) -> u8>(function)(env, receiver $(, $args)*)),
                _ => return None,
            }
        }};
    }
    Some(match signature / 4 {
        0 => dispatch!(;),
        1 => dispatch!(i32; value as i32),
        2 => dispatch!(i64; value),
        3 => dispatch!(u8; value as u8),
        _ => return None,
    })
}

/// Trusted NDK shim capability scoped to the exact current Java Surface
/// witness. The scope implementation owns the real guest-side backing.
struct SurfaceScope {
    begin: unsafe extern "C" fn(Handle, Handle, u32, i32, i32) -> i32,
    end: unsafe extern "C" fn(Handle, Handle) -> i32,
    finish: Option<unsafe extern "C" fn() -> i32>,
}

unsafe fn surface_scope(persistent: bool) -> Option<SurfaceScope> {
    let module = dlopen(b"/fixture/libandroid.so\0".as_ptr(), 2);
    if module.is_null() { return None; }
    let begin = dlsym(module, if persistent { b"ddb_surface_persistent_begin\0".as_ptr() } else { b"ddb_surface_scope_begin\0".as_ptr() });
    let end = dlsym(module, if persistent { b"ddb_surface_persistent_end\0".as_ptr() } else { b"ddb_surface_scope_end\0".as_ptr() });
    let finish = if persistent {
        let symbol = dlsym(module, b"ddb_surface_persistent_finish\0".as_ptr());
        if symbol.is_null() { return None; }
        Some(core::mem::transmute(symbol))
    } else { None };
    if begin.is_null() || end.is_null() { return None; }
    Some(SurfaceScope { begin: core::mem::transmute(begin), end: core::mem::transmute(end), finish })
}

struct AssetScope {
    begin: unsafe extern "C" fn(Handle, Handle) -> i32,
    end: unsafe extern "C" fn(Handle, Handle) -> i32,
    finish: unsafe extern "C" fn() -> i32,
}

/// Start only the explicitly inherited authenticated native broker peer.
/// No manager is bound to the app before a checked Java argument arrives.
unsafe fn asset_scope() -> Option<AssetScope> {
    let module = dlopen(b"/fixture/libandroid.so\0".as_ptr(), 2);
    if module.is_null() { return None; }
    let start = dlsym(module, b"ddb_installed_asset_session_start\0".as_ptr());
    let begin = dlsym(module, b"ddb_installed_asset_scope_begin\0".as_ptr());
    let end = dlsym(module, b"ddb_installed_asset_scope_end\0".as_ptr());
    let finish = dlsym(module, b"ddb_installed_asset_session_end\0".as_ptr());
    if [start, begin, end, finish].iter().any(|p| p.is_null()) { return None; }
    let start: unsafe extern "C" fn() -> i32 = core::mem::transmute(start);
    if start() != 0 { return None; }
    Some(AssetScope { begin: core::mem::transmute(begin), end: core::mem::transmute(end), finish: core::mem::transmute(finish) })
}

type AudioFinish = unsafe extern "C" fn() -> i32;
unsafe fn audio_session() -> Option<AudioFinish> {
    let module = dlopen(b"/fixture/libOpenSLES.so\0".as_ptr(), 2);
    if module.is_null() { return None; }
    let start = dlsym(module, b"ddb_installed_audio_start\0".as_ptr());
    let finish = dlsym(module, b"ddb_installed_audio_finish\0".as_ptr());
    if start.is_null() || finish.is_null() { return None; }
    let start: unsafe extern "C" fn() -> i32 = core::mem::transmute(start);
    if start() != 0 { return None; }
    Some(core::mem::transmute(finish))
}

fn calls(env: *mut Env, scope: Option<&SurfaceScope>, assets: Option<&AssetScope>, audio: Option<AudioFinish>, thread_mode: bool) -> Option<()> {
    let mut call_index = 0;
    let mut asset_calls = 0;
    loop {
        let mut buf = [0u8; 192];
        let len = read_name(&mut buf)?;
        let line = &buf[..len];
        if line == b"END" {
            if let Some(finish) = scope.and_then(|s| s.finish) {
                if unsafe { finish() } != 0 { return None; }
            }
            if threads::failed() || (thread_mode && threads::completed() == 0) { return None; }
            if let Some(assets) = assets {
                if asset_calls == 0 || unsafe { (assets.finish)() } != 0 { return None; }
                if !emit(b"ASSET_END_ACK\n") { return None; }
            }
            if let Some(finish) = audio {
                if unsafe { finish() } != 0 || !emit(b"AUDIO_END_ACK\n") { return None; }
            }
            return (call_index > 0 && emit(b"GENERAL_END\n")).then_some(());
        }
        if call_index >= MAX_CALLS && !unsafe { LIVE } { return None; }
        let slot = call_slot(call_index);
        unsafe { ISSUED = call_index.min(MAX_CALLS); }
        let mut fields = line.split(|&b| b == b' ');
        if fields.next()? != b"C" { return None; }
        let id = g::index(fields.next()?)?;
        let packet = g::Call::parse(fields)?;
        let (function, receiver, signature, reference, second) = unsafe {
            let state = &mut *env.cast::<State>();
            if id >= state.plan.method_count || state.native[id].is_null() || state.failed { return None; }
            let method = state.plan.methods[id];
            if !method.valid_packet(packet, state.plan.class_count) { return None; }
            state.packet = packet;
            if packet.kind == g::REF_STRING { string_payload(&mut state.utf16, &mut state.utf8, packet.utf16, packet.utf8)?; }
            if method.signature == 34 {
                let mut line = [0u8; 80];
                let len = read_name(&mut line)?;
                let fields = line[..len].strip_prefix(b"SECOND_STRING ")?;
                let header = g::SecondString::parse(fields.split(|&b| b == b' '))?;
                if !header.valid(packet) { return None; }
                state.second.header = header;
                state.second.live = header.kind == g::REF_STRING;
                if state.second.live {
                    string_payload(&mut state.second.units, &mut state.second.bytes, header.utf16, header.utf8)?;
                    if header.alias && (state.second.units[..header.utf16] != state.utf16[..packet.utf16]
                        || state.second.bytes[..header.utf8] != state.utf8[..packet.utf8]) { return None; }
                }
            }
            if matches!(packet.kind, g::REF_BYTE_ARRAY | g::REF_INT_ARRAY) { arrays::read_input(state)?; }
            state.call = slot;
            state.active_method = Some(id);
            state.receiver_live = true;
            state.argument_live = matches!(packet.kind, g::REF_STRING | g::REF_OBJECT | g::REF_SURFACE | g::REF_BYTE_ARRAY | g::REF_INT_ARRAY | g::REF_ASSET);
            let receiver = ptr::addr_of_mut!(state.receiver_tokens[slot]).cast();
            let reference = if state.argument_live { ptr::addr_of_mut!(state.argument_tokens[slot]).cast() }
                else { null_mut() };
            let second = if state.second.live { ptr::addr_of_mut!(state.second.token[slot]).cast() }
                else { null_mut() };
            (state.native[id], receiver, method.signature, reference, second)
        };
        if !threads::begin_call(signature) { return None; }
        if signature == g::REFLECTION {
            let result = unsafe { reflection::invoke(env, function, receiver)? };
            if !threads::finish_call() { return None; }
            unsafe { reflection::finish(env, result)?; }
            call_index += 1;
            continue;
        }
        if matches!(signature, 30 | 31) {
            let result = unsafe {
                match signature {
                    30 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle) -> Handle>(function)(env, receiver),
                    31 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle) -> Handle>(function)(env, receiver, reference),
                    _ => return None,
                }
            };
            if !threads::finish_call() { return None; }
            unsafe { strings::receipt(&mut *env.cast::<State>(), result, signature)?; }
            let state = unsafe { &mut *env.cast::<State>() };
            state.active_method = None; state.receiver_live = false; state.argument_live = false;
            state.class_live = false; state.argument_class_live = false;
            state.utf16.fill(0); state.utf8.fill(0); state.strings.reset();
            call_index += 1;
            continue;
        }
        if g::array_signature(signature).is_some() {
            let result = unsafe {
                match signature {
                    23 | 24 => {
                        core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle)>(function)(env, receiver, reference);
                        null_mut()
                    },
                    25 | 26 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle) -> Handle>(function)(env, receiver),
                    27 | 28 => core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle) -> Handle>(function)(env, receiver, reference),
                    _ => return None,
                }
            };
            // Receipt validates the actual returned local token before expiry.
            if !threads::finish_call() { return None; }
            unsafe { arrays::receipt(&mut *env.cast::<State>(), result, signature)?; }
            let state = unsafe { &mut *env.cast::<State>() };
            state.active_method = None; state.receiver_live = false; state.argument_live = false;
            state.class_live = false; state.argument_class_live = false;
            state.arrays.reset();
            call_index += 1;
            continue;
        }
        unsafe {
            if FRAME_STAGE == 3 && signature == 3 {
                let method = &(*env.cast::<State>()).plan.methods[id];
                if &method.name[..method.len] == b"nativeRender" {
                    deliver_packs(env);
                    play::deliver(env);
                    trace_eos(call_index);
                    if LIVE { patch::frame(); }
                    input::deliver(env);
                }
            }
        }
        let result = if packet.kind == g::REF_SURFACE {
            let scope = scope?;
            let [generation, width, height] = packet.args;
            if unsafe { (scope.begin)(env.cast(), reference, generation as u32, width as i32, height as i32) } != 0 {
                return None;
            }
            let result = unsafe { call(function, env, receiver, signature, packet, reference, second) };
            // End is mandatory even if the typed call reports a failure.
            let disposition = unsafe { (scope.end)(env.cast(), reference) };
            if scope.finish.is_some() {
                if !matches!(disposition, 0 | 1) { return None; }
                let words = [15u32, disposition as u32, generation as u32, width as u32, height as u32, 0];
                let boundary: [u8; 24] = core::array::from_fn(|i| words[i / 4].to_le_bytes()[i % 4]);
                // Combined services already dedicate FD7/8 to graphics.
                // The trusted lifetime boundary follows the same isolated
                // channel; JNI stdout remains exclusively typed control.
                let fd = if assets.is_some() && audio.is_some() { 7 } else { 1 };
                if unsafe { super::write(fd, boundary.as_ptr(), boundary.len()) } != boundary.len() as isize {
                    return None;
                }
            } else {
                if disposition == -2 {
                    let message = b"DDB installed Surface call refused: no completed native post\n";
                    unsafe { super::write(2, message.as_ptr(), message.len()); }
                }
                if disposition != 0 { return None; }
            }
            result?
        } else if signature == 35 {
            unsafe { diag_text(b"calling initJni\0".as_ptr().cast()); }
            let result = unsafe { call(function, env, receiver, signature, packet, reference, second)? };
            unsafe { diag_text(b"returned initJni\0".as_ptr().cast()); }
            result
        } else if packet.kind == g::REF_ASSET {
            let assets = assets?;
            if unsafe { (assets.begin)(env.cast(), reference) } != 0 { return None; }
            let result = unsafe { call(function, env, receiver, signature, packet, reference, second) };
            if unsafe { (assets.end)(env.cast(), reference) } != 0 { return None; }
            asset_calls += 1;
            result?
        } else {
            unsafe { call(function, env, receiver, signature, packet, reference, second)? }
        };
        if !threads::finish_call() { return None; }
        unsafe {
            let state = &mut *env.cast::<State>();
            state.active_method = None;
            arrays::expire_locals(-1, null_mut());
            // Local guest class handles expire at every native return.
            state.class_live = false;
            state.argument_class_live = false;
            state.receiver_live = false;
            state.argument_live = false;
            state.utf16.fill(0);
            state.utf8.fill(0);
            if state.failed || state.chars_borrowed || state.utf_borrowed || state.second.chars_borrowed || state.second.utf_borrowed || !g::result_valid(signature, result) {
                return None;
            }
            state.second.reset();
            state.callbacks.reset();
        }
        if !write_result(result) { return None; }
        call_index += 1;
    }
}

pub(super) fn run(surface_mode: bool, asset_mode: bool, audio_mode: bool, thread_mode: bool, persistent: bool, callback_mode: bool) -> i32 {
    let Some(plan) = Plan::read(read_name) else { return 20; };
    if (plan.methods[..plan.method_count].iter().any(|method| g::surface_signature(method.signature)) && !surface_mode)
        || (plan.methods[..plan.method_count].iter().any(|method| g::asset_signature(method.signature)) && !asset_mode)
        || (surface_mode && asset_mode && !audio_mode) || thread_mode && (surface_mode || asset_mode || audio_mode) { return 20; }
    if callback_mode && (thread_mode || (!(surface_mode && asset_mode && audio_mode && persistent)
        && (surface_mode || asset_mode || audio_mode || plan.methods[..plan.method_count].iter().any(|method| !g::primitive_signature(method.signature))))) { return 20; }
    let scope = if surface_mode {
        let Some(scope) = (unsafe { surface_scope(persistent) }) else { return 26; };
        Some(scope)
    } else { None };
    let assets = if asset_mode {
        let Some(assets) = (unsafe { asset_scope() }) else { return 27; };
        Some(assets)
    } else { None };
    let audio = if audio_mode {
        let Some(finish) = (unsafe { audio_session() }) else { return 28; };
        Some(finish)
    } else { None };
    let mut functions = Native {
        reserved: [null_mut(); 4], get_version: Some(get_version), slot5: null_mut(),
        find_class: Some(find_class), slots7_20: {
            let mut slots = [null_mut(); 14];
            slots[7-7] = from_reflected as Handle;
            slots[8-7] = from_reflected as Handle;
            slots[9-7] = to_reflected as Handle;
            slots[10-7] = probe_super as Handle;
            slots[15-7] = diag_pending as Handle;
            slots[17-7] = diag_clear as Handle;
            slots[18-7] = report_fatal as Handle;
            slots[19-7] = push_frame as Handle;
            slots[20-7] = pop_frame as Handle;
            slots
        }, new_global_ref: Some(diag_global),
        delete_global_ref: Some(diag_drop), delete_local_ref: Some(delete_local), is_same_object: Some(same_object),
        slots25_30: [null_mut(), null_mut(), null_mut(), null_mut(), diag_call as Handle, new_object_values as Handle], get_object_class: Some(object_class), is_instance_of: Some(probe_instance),
        get_method_id: if callback_mode { Some(callbacks::get_method_id) } else if asset_mode { Some(diag_method) } else { Some(reflection::method_id) }, slots34_35: [null_mut(), diag_call as Handle], call_object_method_a: Some(call_object_values),
        slots37_50: {let mut t=[null_mut();14];t[39-37]=call_int_values as Handle;t[50-37]=input::call_int as Handle;t}, call_int_method_a: if callback_mode { Some(callbacks::call_int_method_a) } else { Some(call_int_values) }, slots52_53: [null_mut(), frame_long as Handle], call_long_method_a: None, slots55_62: {let mut t=[null_mut();8];t[56-55]=input::call_float as Handle;t[62-55]=send_probe as Handle;t}, call_void_method_a: if callback_mode { Some(callbacks::call_void_method_a) } else { Some(call_void_values) }, slots64_112: {
            let mut slots = [null_mut(); 49];
            slots[94-64] = diag_method as Handle;
            slots[95-64] = split_field as Handle;
            slots
        },
        get_static_method_id: Some(diag_method), slots114_118: [diag_call as Handle, diag_call as Handle, call_object_values as Handle, offline_result as Handle, offline_result as Handle], call_static_boolean_method_a: None, slots120_162: {
            let mut slots = [null_mut(); 43];
            for i in 129..=134 { slots[i-120]=offline_result as Handle; }
            for i in 135..=137 { slots[i-120]=offline_scale as Handle; }
            for i in 141..=143 { slots[i-120]=offline_void as Handle; }
            slots[144-120] = diag_method as Handle;
            slots[145-120] = build_field as Handle;
            slots
        }, new_string: Some(strings::new_string), get_string_length: Some(string_length), get_string_chars: Some(string_chars), release_string_chars: Some(release_chars), new_string_utf: Some(strings::new_string_utf),
        get_string_utf_length: Some(string_utf_length), get_string_utf_chars: Some(string_utf_chars), release_string_utf_chars: Some(release_utf_chars),
        get_array_length: Some(probe_length), slot172: probe_object_array as Handle, get_object_array_element: Some(probe_element),
        slots174_175: [set_elem as Handle,null_mut()], new_byte_array: Some(arrays::new_byte), slots177_178: [null_mut(); 2], new_int_array: Some(arrays::new_int),
        slots180_199: {
            let mut slots = [null_mut(); 20];
            slots[184-180] = probe_bytes as Handle;
            slots[192-180] = release_bytes as Handle;
            slots
        }, get_byte_array_region: Some(arrays::get_byte_region), slots201_202: [null_mut(); 2],
        get_int_array_region: Some(arrays::get_int_region), slots204_207: [null_mut(); 4], set_byte_array_region: Some(arrays::set_byte_region),
        slots209_210: [null_mut(); 2], set_int_array_region: Some(arrays::set_int_region), slots212_214: [null_mut(); 3],
        register_natives: Some(register), unregister_natives: Some(probe_unregister), slots217_218: [null_mut(); 2], get_java_vm: Some(threads::owner_vm), slots220_227: [null_mut(); 8],
        exception_check: Some(diag_check),
    };
    unsafe extern "C" { fn access(path: *const c_char, mode: i32) -> i32; }
    let probe = persistent && asset_mode && !thread_mode
        && unsafe { app::load() };
    if probe { workers::fill(&mut functions); }
    let mut state = State { prefix: Env { slots: &functions }, plan, native: [null_mut(); MAX_METHODS],
        class_tokens: [0; MAX_CLASSES], startup_live: [false; MAX_CLASSES], receiver_tokens: [0; MAX_CALLS],
        argument_tokens: [0; MAX_CALLS], argument_class_tokens: [0; MAX_CALLS],
        local_class_tokens: [0; MAX_CALLS], active_method: None, call: 0, class_live: false,
        argument_class_live: false, receiver_live: false, argument_live: false, packet: g::Call::primitives([0; 3]),
        utf16: [0; g::MAX_UTF16], utf8: [0; g::MAX_UTF8 + 1], chars_borrowed: false, utf_borrowed: false, arrays: arrays::Arrays::new(), strings: strings::Strings::new(), second: strings::SecondInput::new(), callbacks: callbacks::Callbacks::new(callback_mode),
        reflection: reflection::Scope::new(), ready: false, failed: false };
    let env = ptr::addr_of_mut!(state.prefix);
    let invoke = Invoke { reserved: [null_mut(); 3], destroy_vm: None, attach_current_thread: Some(threads::attach),
        detach_current_thread: Some(threads::detach), get_env: Some(threads::get_env), attach_current_thread_as_daemon: None };
    let mut vm = GeneralVm { prefix: Vm { slots: &invoke }, env };
    let mut worker_functions = Native { get_version: Some(threads::worker_version),
        get_java_vm: Some(threads::worker_vm), ..Native::empty() };
    if probe {
        threads::enable_probe();
        unsafe { LIVE = access(b"/ddb-live/gl\0".as_ptr().cast(), 0) == 0; }
        // Unity's network thread asks java.net.ProxySelector for a proxy unless
        // this is set. Workers have no Java objects here, and an unchecked null
        // byte[] crashes them. An empty value selects a direct connection.
        unsafe extern "C" { fn setenv(name: *const c_char, value: *const c_char, overwrite: i32) -> i32; }
        if unsafe { setenv(b"UNITY_PROXYSERVER\0".as_ptr().cast(), b"\0".as_ptr().cast(), 0) } != 0 { return 20; }
        worker_functions.exception_check = Some(threads::no_exception);
        workers::install(&mut worker_functions);
    }
    let mut refresh_functions; // Declared here so that it outlives the thread using it.
    if probe {
        refresh_functions = Native { get_version: Some(threads::worker_version), get_java_vm: Some(threads::worker_vm),
            exception_check: Some(threads::no_exception), ..Native::empty() };
        workers::install(&mut refresh_functions);
        unsafe { refresh::install(&mut refresh_functions); }
    }
    // Each attachment receives a distinct guest Env address; no reused
    // stale worker Env aliases a later attachment.
    let mut worker_envs: [Env; threads::MAX_ATTACH] = core::array::from_fn(|_| Env { slots: &worker_functions });
    threads::initialize(ptr::addr_of_mut!(vm.prefix), env, worker_envs.as_mut_ptr(), thread_mode);
    // This same fixed path is staged by the existing signed exact graph gate.
    let trace = |msg: &[u8]| unsafe { super::write(2, msg.as_ptr(), msg.len()); };
    trace(b"Probe: opening entry\n");
    let library = unsafe { dlopen(b"/fixture/libddb_admitted_module.so\0".as_ptr(), 2) };
    if library.is_null() { return 21; }
    let symbol = unsafe { dlsym(library, b"JNI_OnLoad\0".as_ptr()) };
    if symbol.is_null() { return 22; }
    let on_load: OnLoadFn = unsafe { core::mem::transmute(symbol) };
    trace(b"Probe: calling JNI_OnLoad\n");
    let version = unsafe { on_load(ptr::addr_of_mut!(vm.prefix), null_mut()) };
    trace(b"Probe: JNI_OnLoad returned\n");
    if version != abi::VERSION { trace(b"Probe: unexpected version\n"); }
    if state.failed { trace(b"Probe: JNI operation failed\n"); }
    if state.native[..state.plan.method_count].iter().any(|p| p.is_null()) { trace(b"Probe: missing registrations\n"); }
    if version != abi::VERSION
        || threads::failed() || state.failed || state.native[..state.plan.method_count].iter().enumerate().any(|(i,p)| p.is_null() && !matches!(state.plan.methods[i].signature, 0 | 3 | 4 | 12 | 35 | 37)) {
        return 23;
    }
    state.ready = true;
    trace(b"Probe: registration accepted\n");
    if threads::probe_enabled() {
        unsafe {
            let sdk = dlopen(tag(17).cast(), 2);
            if !sdk.is_null() {
                let init = dlsym(sdk, b"JNI_OnLoad\0".as_ptr());
                if !init.is_null() {
                    let load: OnLoadFn = core::mem::transmute(init);
                    if load(ptr::addr_of_mut!(vm.prefix), null_mut()) > 0 {
                        trace(b"Probe: EOS JNI_OnLoad returned successfully\n");
                    }
                }
            }
        }
    }
    state.startup_live.fill(false);
    let mut ack = [0u8; 16];
    if !emit(b"GENERAL_READY\n") || read_name(&mut ack) != Some(5) || &ack[..5] != b"START" { return 24; }
    if calls(env, scope.as_ref(), assets.as_ref(), audio, thread_mode).is_some() { 0 } else { 25 }
}
