//! What the test can ask for, and what Java tells the game.
use crate::{objects, jni::{number::*, Jni}, platform, see};
use ddb_fixture_jni::{Env, Handle};
use std::{ptr::null_mut, sync::{atomic::{AtomicI64, Ordering}, Mutex}};

const PLAYER: &str = "com/unity3d/player/UnityPlayer";
const FRAME_CALLBACK: &str = "android/view/Choreographer$FrameCallback";
/// The number that the game gives to its frame callback.
const PROXY: i64 = 7_000_000_001;
static LAST_FRAME: AtomicI64 = AtomicI64::new(0);
/// Handles that a later command needs.
static KEPT: Mutex<Vec<usize>> = Mutex::new(Vec::new());

pub fn run(jni: Jni, command: &str) {
    let (word, rest) = command.split_once(' ').unwrap_or((command, ""));
    let numbers = || rest.split(' ').map(|n| n.parse::<i64>().unwrap()).collect::<Vec<_>>();
    match word {
        "register" => crate::register(jni),
        "start" => start(jni),
        "event" => { let n = numbers(); platform::EVENTS.lock().unwrap().push_back((n[0] as i32, n[1] as u32, n[2] as u32)); }
        "point" => {
            let mut n = rest.split(' ');
            let action = n.next().unwrap().parse().unwrap();
            let mut bits = || n.next().unwrap().parse::<f32>().unwrap().to_bits();
            platform::EVENTS.lock().unwrap().push_back((action, bits(), bits()));
        }
        "field" => {
            // Multiline, secret and limit, then the text.
            let n: Vec<_> = rest.splitn(4, ' ').collect();
            let flag = |i: usize| n[i].parse::<i64>().unwrap();
            let text = java(jni, n[3]) as i64;
            jni.ask::<()>(VOID_V, null_mut(), PLAYER, "showSoftInput", "(Ljava/lang/String;IZZZZLjava/lang/String;IZZ)V", &[text, 0, 0, flag(0), flag(1), 0, 0, flag(2), 0, 0]);
        }
        "field-text" => { let text = java(jni, rest) as i64; jni.ask::<()>(VOID_V, null_mut(), PLAYER, "setSoftInputStr", "(Ljava/lang/String;)V", &[text]); }
        "field-hide" => jni.ask::<()>(VOID_V, null_mut(), PLAYER, "hideSoftInput", "()V", &[]),
        "field-limit" => jni.ask::<()>(VOID_V, null_mut(), PLAYER, "setCharacterLimit", "(I)V", &[3]),
        "copy" => { let text = java(jni, rest) as i64; jni.ask::<()>(VOID_V, null_mut(), PLAYER, "setClipboardText", "(Ljava/lang/String;)V", &[text]); }
        "copy-long" => { let text = java(jni, &"é".repeat(rest.parse().unwrap())) as i64; jni.ask::<()>(VOID_V, null_mut(), PLAYER, "setClipboardText", "(Ljava/lang/String;)V", &[text]); }
        "paste" => { let text = jni.ask::<Handle>(OBJECT_V, null_mut(), PLAYER, "getClipboardText", "()Ljava/lang/String;", &[]); see(format!("pasted {:?}", jni.text(text))); }
        "text" => text(jni),
        "conversion" => conversion(jni),
        "arrays" => arrays(jni),
        "names" => names(jni),
        "device" => device(jni),
        "certificates" => certificates(jni),
        "worker" => worker(jni),
        "packs" => for pack in rest.split(' ') { let pack = java(jni, pack) as i64; jni.ask::<()>(VOID_V, null_mut(), PLAYER, "getAssetPackState", "(Ljava/lang/String;Lcom/unity3d/player/IAssetPackManagerStatusQueryCallback;)V", &[pack, 0]); }
        "keychain" => {
            const SDK: &str = "com/epicgames/mobile/eossdk/EOSSDK";
            match rest.split_once('=') {
                Some((key, value)) => {
                    let done = jni.ask::<u8>(STATIC_BOOLEAN_V, null_mut(), SDK, "Keychain_WriteValue", "(Ljava/lang/String;Ljava/lang/String;)Z", &[java(jni, key) as i64, java(jni, value) as i64]);
                    see(format!("wrote {done}"));
                }
                None => { let value = jni.ask::<Handle>(STATIC_OBJECT_V, null_mut(), SDK, "Keychain_ReadValue", "(Ljava/lang/String;)Ljava/lang/String;", &[java(jni, rest) as i64]); see(format!("read {:?}", jni.text(value))); }
            }
        }
        "sound" => {
            for (to, from) in platform::MIXER.iter().zip(numbers()) { to.store(from as i32, Ordering::Relaxed); }
            jni.ask::<()>(VOID_V, null_mut(), "org/fmod/FMODAudioDevice", "start", "()V", &[]);
        }
        "silence" => jni.ask::<()>(VOID_V, null_mut(), "org/fmod/FMODAudioDevice", "stop", "()V", &[]),
        "no-sound" => assert!(jni.method(jni.class("org/fmod/FMODAudioDevice"), "start", "()V").is_null()),
        "frames" => {
            // Two refreshes, 60 of which come per second.
            let first = LAST_FRAME.load(Ordering::Relaxed);
            assert!(first > 0);
            for _ in 0..200 { if LAST_FRAME.load(Ordering::Relaxed) > first + 20_000_000 { break; } std::thread::sleep(std::time::Duration::from_millis(5)); }
            let passed = LAST_FRAME.load(Ordering::Relaxed) - first;
            assert!(passed > 20_000_000 && passed % 16_666_667 == 0, "{passed}");
        }
        "sign-in" => sign_in(jni),
        "classes" => objects::classes(jni),
        "epic" => objects::epic(jni),
        "references" => objects::references(jni),
        "games" => objects::games(jni),
        "refuse" => return objects::refuse(jni, rest),
        "own-thread" => std::thread::spawn(|| attached(objects::worker)).join().unwrap(),
        "many-threads" => many_threads(),
        "crash" => panic!("as asked"),
        other => panic!("unknown command {other}"),
    }
    assert!(!jni.failing(), "the bridge refused something in {command}");
}

fn java(jni: Jni, text: &str) -> Handle {
    let string = jni.string(&text.encode_utf16().collect::<Vec<_>>());
    assert!(!string.is_null());
    string
}

/// How Unity asks for frame callbacks.
fn start(jni: Jni) {
    let proxies = jni.objects(2, "java/lang/Class");
    assert_eq!(jni.objects(3, "java/lang/Class"), null_mut());
    let bridge = jni.class("bitter/jnibridge/JNIBridge");
    let make = jni.static_method(bridge, "newInterfaceProxy", "(J[Ljava/lang/Class;)Ljava/lang/Object;");
    let proxy: Handle = jni.call(STATIC_OBJECT_V, bridge, make, &[PROXY, proxies as i64]);
    assert!(!proxy.is_null());
    let message: Handle = jni.ask(OBJECT_V, null_mut(), "android/os/Handler", "obtainMessage", "(I)Landroid/os/Message;", &[0]);
    jni.ask::<()>(VOID_V, message, "android/os/Message", "sendToTarget", "()V", &[]);
    assert!(LAST_FRAME.load(Ordering::Relaxed) > 0, "no first frame");
}
/// JNIBridge.invoke, which Java calls for the methods of the proxy.
pub unsafe extern "system" fn invoke(env: *mut Env, _: Handle, key: i64, class: Handle, method: Handle, args: Handle) -> Handle {
    let jni = Jni(env);
    assert_eq!(key, PROXY);
    if class == jni.class("android/os/Handler$Callback") {
        assert_eq!(method, jni.method(class, "handleMessage", "(Landroid/os/Message;)Z"));
        see("message");
        return null_mut();
    }
    assert_eq!(class, jni.class(FRAME_CALLBACK));
    assert_eq!(method, jni.method(class, "doFrame", "(J)V"));
    // What Unity asks on both threads that get here.
    let text = jni.method(jni.class("java/lang/reflect/Method"), "toString", "()Ljava/lang/String;");
    assert!(!text.is_null() && jni.is(jni.element(args, 0), "java/lang/Long") == (LAST_FRAME.load(Ordering::Relaxed) > 0));
    let time: i64 = jni.ask(LONG_V, jni.element(args, 0), "java/lang/Long", "longValue", "()J", &[]);
    let before = LAST_FRAME.swap(time, Ordering::Relaxed);
    assert!(time > before, "time went back");
    jni.ask::<()>(VOID_V, null_mut(), "android/view/Choreographer", "postFrameCallback", "(Landroid/view/Choreographer$FrameCallback;)V", &[0]);
    null_mut()
}

/// nativeInjectEvent: everything that Unity reads from an event.
pub unsafe extern "system" fn event(env: *mut Env, _: Handle, event: Handle, _: i32) -> u8 {
    let jni = Jni(env);
    assert!(jni.is(event, "android/view/InputEvent") && !jni.is(event, "android/view/View"));
    let keys = jni.is(event, "android/view/KeyEvent");
    let class = if keys { "android/view/KeyEvent" } else { "android/view/MotionEvent" };
    assert_eq!(jni.class_of(event), jni.class(class));
    let int = |name: &str| jni.ask::<i32>(INT_V, event, class, name, "()I", &[]);
    let one = |name: &str, n: i64| jni.ask::<i32>(INT_V, event, class, name, "(I)I", &[n]);
    let float = |name: &str, n: i64| jni.ask::<f32>(FLOAT_V, event, class, name, "(I)F", &[n]);
    let long = |name: &str| jni.ask::<i64>(LONG_V, event, class, name, "()J", &[]);
    assert!(long("getEventTime") >= long("getDownTime") && long("getDownTime") > 0);
    // Unity keeps a copy.
    let copy: Handle = if keys { jni.ask(NEW_OBJECT_V, jni.class(class), class, "<init>", "(Landroid/view/KeyEvent;)V", &[event as i64]) }
        else { jni.ask(STATIC_OBJECT_V, jni.class(class), class, "obtain", "(Landroid/view/MotionEvent;)Landroid/view/MotionEvent;", &[event as i64]) };
    assert!(!copy.is_null());
    if keys {
        let map: Handle = jni.ask(STATIC_OBJECT_V, null_mut(), "android/view/KeyCharacterMap", "load", "(I)Landroid/view/KeyCharacterMap;", &[int("getDeviceId").into()]);
        let typed = jni.ask::<i32>(INT_V, map, "android/view/KeyCharacterMap", "get", "(II)I", &[int("getKeyCode").into(), 0]);
        let letters: Handle = jni.ask(OBJECT_V, event, class, "getCharacters", "()Ljava/lang/String;", &[]);
        assert!(jni.text(letters).is_empty());
        see(format!("key {} {} meta {:#x} char {} layout {typed} repeat {} source {:#x} device {}", if int("getAction") == 0 { "down" } else { "up" },
            int("getKeyCode"), int("getMetaState"), int("getUnicodeChar"), int("getRepeatCount"), int("getSource"), int("getDeviceId")));
    } else {
        assert_eq!((int("getPointerCount"), one("getPointerId", 0), int("getHistorySize"), int("getActionMasked")), (1, 0, 0, int("getAction")));
        assert_eq!((float("getAxisValue", 0), float("getAxisValue", 1)), (float("getX", 0), float("getY", 0)));
        see(format!("pointer {} at {} {} buttons {} pressure {} wheel {} source {:#x} tool {}", int("getAction"), float("getX", 0), float("getY", 0), int("getButtonState"),
            float("getPressure", 0), float("getAxisValue", 9), int("getSource"), one("getToolType", 0)));
    }
    1
}

pub unsafe extern "system" fn field_text(env: *mut Env, _: Handle, text: Handle) { see(format!("field {:?}", String::from_utf16_lossy(&Jni(env).units(text)))); }
pub unsafe extern "system" fn field_selection(_: *mut Env, _: Handle, start: i32, length: i32) { see(format!("cursor {start} {length}")); }
pub unsafe extern "system" fn field_visible(_: *mut Env, _: Handle, visible: u8) { see(format!("keyboard {visible}")); }
pub unsafe extern "system" fn field_closed(_: *mut Env, _: Handle) { see("field closed"); }
pub unsafe extern "system" fn field_canceled(_: *mut Env, _: Handle) { see("field canceled"); }
pub unsafe extern "system" fn pack_state(env: *mut Env, _: Handle, name: Handle, status: i32, error: i32) { see(format!("pack {} {status} {error}", Jni(env).text(name))); }

/// Every way for text between Java and the game.
fn text(jni: Jni) {
    for text in ["", "plain", "Grüße, 世界", "😀", "a😀b\u{10ffff}", "line\nline"] {
        let units: Vec<_> = text.encode_utf16().collect();
        let string = jni.string(&units);
        assert_eq!((jni.units(string), jni.text(string)), (units.clone(), text.into()));
        // The same text is the same object, from either form.
        assert_eq!(string, jni.string(&units));
        assert_eq!(string, jni.string_utf(&std::ffi::CString::new(text).unwrap()));
        jni.forget(string);
        assert_eq!(jni.text(string), text);
    }
    // Half a pair is not text, but Java can hold it. So can a zero.
    for units in [&[0xd83d][..], &[0xde00, 0xd83d], &[b'a'.into(), 0, b'b'.into()]] { assert_eq!(jni.units(jni.string(units)), units); }
    assert_eq!(jni.bytes(jni.string(&[0])), [0xc0, 0x80]);
    assert_eq!(jni.units(jni.string_utf(c"\xed\xa0\xbd\xed\xb8\x80")), "😀".encode_utf16().collect::<Vec<_>>());
    let long = "é".repeat(100_000);
    assert_eq!(jni.text(java(jni, &long)), long);
}
/// new String(bytes, charset) and String.getBytes(charset), which Unity prefers.
fn conversion(jni: Jni) {
    for text in ["Hello", "Grüße 😀", ""] {
        let bytes = jni.array(text.as_bytes());
        assert_eq!(jni.length(bytes), text.len() as i32);
        let string: Handle = jni.ask(NEW_OBJECT_V, jni.class("java/lang/String"), "java/lang/String", "<init>", "([BLjava/lang/String;)V", &[bytes as i64, 0]);
        assert!(!string.is_null(), "{text:?} got lost");
        assert_eq!(jni.text(string), text);
        let back: Handle = jni.ask(OBJECT_V, string, "java/lang/String", "getBytes", "(Ljava/lang/String;)[B", &[0]);
        assert_eq!(jni.data(back), text.as_bytes());
        jni.forget(bytes);
    }
}
fn arrays(jni: Jni) {
    // Far more than exist at once, so each must be given back.
    for i in 0..200u8 { let array = jni.array(&[i; 100]); assert!(!array.is_null(), "array {i}"); assert_eq!(jni.data(array), [i; 100]); jni.forget(array); }
    let array = jni.array(&[1, 2, 3, 4]);
    jni.change(array, 1, &[8, 9]);
    assert_eq!(jni.data(array), [1, 8, 9, 4]);
    let large = jni.array(&[7; 65536]);
    assert_eq!(jni.data(large), [7; 65536]);
    // Not given back: these end with the frame.
    for _ in 0..20 { assert!(!jni.array(&[1]).is_null()); }
}
fn names(jni: Jni) {
    let ask = |class: &str, name: &str, signature: &str| jni.text(jni.ask::<Handle>(OBJECT_V, null_mut(), class, name, signature, &[]));
    assert_eq!(ask("android/content/Context", "getPackageName", "()Ljava/lang/String;"), "org.example.app");
    assert_eq!(ask("android/content/Context", "getPackageCodePath", "()Ljava/lang/String;"), "/base.apk");
    assert_eq!(ask("java/io/File", "getAbsolutePath", "()Ljava/lang/String;"), "/tmp");
    let library = |name: &str| {
        let path: Handle = jni.ask(OBJECT_V, null_mut(), "java/lang/ClassLoader", "findLibrary", "(Ljava/lang/String;)Ljava/lang/String;", &[java(jni, name) as i64]);
        if path.is_null() { "none".into() } else { jni.text(path) }
    };
    assert_eq!([library("android"), library("missing"), library("../android")], ["/fixture/libandroid.so", "none", "none"]);
    let info: Handle = jni.ask(OBJECT_V, null_mut(), "android/content/Context", "getApplicationInfo", "()Landroid/content/pm/ApplicationInfo;", &[]);
    let field = jni.method(jni.class("android/content/pm/ApplicationInfo"), "splitPublicSourceDirs", "[Ljava/lang/String;");
    let splits: Handle = jni.call(95, info, field, &[]);
    assert_eq!(jni.length(splits), 2);
    assert_eq!([0, 1].map(|i| jni.text(jni.element(splits, i))), ["/fixture/split_one.apk", "/fixture/split_two.apk"]);
    assert_eq!([jni.element(splits, 2), jni.element(splits, -1)], [null_mut(); 2]);
}

/// How Unity asks for the ID of the device.
fn device(jni: Jni) {
    const SETTINGS: &str = "android/provider/Settings$Secure";
    let resolver: Handle = jni.ask(OBJECT_V, null_mut(), "android/content/Context", "getContentResolver", "()Landroid/content/ContentResolver;", &[]);
    let field = jni.method(jni.class(SETTINGS), "ANDROID_ID", "Ljava/lang/String;");
    let name: Handle = jni.call(145, null_mut(), field, &[]);
    assert!(!resolver.is_null());
    let read = |name: Handle| jni.ask::<Handle>(STATIC_OBJECT_V, null_mut(), SETTINGS, "getString", "(Landroid/content/ContentResolver;Ljava/lang/String;)Ljava/lang/String;", &[resolver as i64, name as i64]);
    assert!(read(java(jni, "bluetooth_name")).is_null() && read(null_mut()).is_null());
    see(format!("device {}", jni.text(read(name))));
}

/// The chain that Unity follows to the trusted certificates.
pub fn certificates(jni: Jni) {
    const FACTORY: &str = "javax/net/ssl/TrustManagerFactory";
    let kind: Handle = jni.ask(STATIC_OBJECT_V, null_mut(), FACTORY, "getDefaultAlgorithm", "()Ljava/lang/String;", &[]);
    assert_eq!(jni.text(kind), "PKIX");
    let factory: Handle = jni.ask(STATIC_OBJECT_V, null_mut(), FACTORY, "getInstance", "(Ljava/lang/String;)Ljavax/net/ssl/TrustManagerFactory;", &[kind as i64]);
    let managers: Handle = jni.ask(OBJECT_V, factory, FACTORY, "getTrustManagers", "()[Ljavax/net/ssl/TrustManager;", &[]);
    assert_eq!(jni.length(managers), 1);
    let manager = jni.element(managers, 0);
    assert!(jni.is(manager, "javax/net/ssl/X509TrustManager") && !jni.is(manager, FACTORY));
    let all: Handle = jni.ask(OBJECT_V, manager, "javax/net/ssl/X509TrustManager", "getAcceptedIssuers", "()[Ljava/security/cert/X509Certificate;", &[]);
    for i in 0..jni.length(all) {
        let certificate = jni.element(all, i);
        assert!(jni.is(certificate, "java/security/cert/Certificate"));
        let data: Handle = jni.ask(OBJECT_V, certificate, "java/security/cert/Certificate", "getEncoded", "()[B", &[]);
        see(format!("certificate {}", String::from_utf8(jni.data(data)).unwrap()));
    }
}

/// Attach this thread, for some work.
fn attached(work: impl FnOnce(Jni)) {
    let machine = platform::MACHINE.load(Ordering::Relaxed);
    // SAFETY: The machine lives as long as the game.
    let functions = unsafe { &*(*machine).slots };
    let mut env = null_mut();
    // SAFETY: As above. The version is the start of what else Java takes.
    assert_eq!(unsafe { functions.attach_current_thread.unwrap()(machine, &mut env, std::ptr::from_ref(&0x10006i32).cast_mut().cast()) }, 0);
    let own = env;
    // SAFETY: As above.
    unsafe {
        assert_eq!((functions.get_env.unwrap()(machine, &mut env, 0x10006), env), (0, own));
        assert_eq!((functions.attach_current_thread.unwrap()(machine, &mut env, null_mut()), env), (0, own));
        assert_eq!(functions.get_env.unwrap()(machine, &mut env, 9), -3);
        assert_eq!(functions.get_env.unwrap()(machine, null_mut(), 0x10006), -1);
        assert_eq!(functions.attach_current_thread.unwrap()(machine, null_mut(), null_mut()), -1);
    }
    work(Jni(own.cast()));
    // SAFETY: As above.
    unsafe { assert_eq!([functions.detach_current_thread.unwrap()(machine), functions.detach_current_thread.unwrap()(machine)], [0, 0]); }
}
/// As many as there is room for, as the one for refreshes also needs a place.
fn many_threads() {
    let (ready, done) = (std::sync::Barrier::new(64), std::sync::Barrier::new(64));
    std::thread::scope(|scope| {
        for _ in 0..63 { scope.spawn(|| attached(|_| { ready.wait(); done.wait(); })); }
        ready.wait();
        let refused = scope.spawn(|| {
            let machine = platform::MACHINE.load(Ordering::Relaxed);
            // SAFETY: The machine lives as long as the game.
            unsafe { (*(*machine).slots).attach_current_thread.unwrap()(machine, &mut null_mut(), null_mut()) }
        }).join().unwrap();
        done.wait();
        assert_eq!(refused, -1);
    });
}

/// A thread of the game that attaches itself to Java.
fn worker(_: Jni) {
    let machine = platform::MACHINE.load(Ordering::Relaxed) as usize;
    let work = move || {
        let machine = machine as *mut ddb_fixture_jni::Vm;
        // SAFETY: The machine lives as long as the game, and this thread attaches itself first and detaches itself last.
        unsafe {
            let functions = &*(*machine).slots;
            let mut env = null_mut();
            assert_eq!(functions.get_env.unwrap()(machine, &mut env, 0x10006), -2);
            assert_eq!(functions.attach_current_thread.unwrap()(machine, &mut env, null_mut()), 0);
            let jni = Jni(env.cast());
            for i in 0..100u8 { let array = jni.array(&[i; 10]); assert_eq!(jni.data(array), [i; 10]); jni.forget(array); }
            assert_eq!(jni.text(jni.string_utf(c"worker 😀")), "worker 😀");
            // It has no Java classes, and hears so.
            assert_eq!(jni.class("java/util/Locale"), null_mut());
            assert!(!jni.failing());
            assert_eq!(functions.detach_current_thread.unwrap()(machine), 0);
            assert_eq!(functions.get_env.unwrap()(machine, &mut env, 0x10006), -2);
        }
    };
    let workers: Vec<_> = (0..8).map(|_| std::thread::spawn(work)).collect();
    for worker in workers { worker.join().unwrap(); }
}

/// Asks the Play Games bridge for the account, and waits for the answer.
fn sign_in(jni: Jni) {
    const HELPER: &str = "com/google/games/bridge/HelperFragment";
    const PENDING: &str = "com/google/games/bridge/TokenPendingResult";
    const HELP: &str = "com/unity3d/player/ReflectionHelper";
    let pending: Handle = jni.ask(STATIC_OBJECT_V, null_mut(), HELPER, "fetchToken", "()V", &[0, 0, 0]);
    let proxy: Handle = jni.ask(STATIC_OBJECT_V, null_mut(), HELP, "newProxyInstance", "()V", &[0, 55, jni.class("com/google/android/gms/common/api/ResultCallback") as i64]);
    let listen = jni.method(jni.class(PENDING), "setResultCallback", "()V");
    assert_eq!(jni.call_array(pending, listen, &[proxy as i64]), pending);
    KEPT.lock().unwrap().push(pending as usize);
}
/// ReflectionHelper.nativeProxyInvoke.
pub unsafe extern "system" fn callback(env: *mut Env, _: Handle, key: i64, name: Handle, args: Handle) -> Handle {
    const TOKEN: &str = "com/google/games/bridge/TokenResult";
    let jni = Jni(env);
    assert!(jni.element(args, 1).is_null());
    if key != 55 { see(format!("told {key} {}", jni.text(name))); return null_mut(); }
    assert_eq!((key, jni.text(name).as_str(), jni.length(args)), (55, "onResult", 1));
    let result = jni.element(args, 0);
    assert_eq!(jni.class_of(result), jni.class(TOKEN));
    let get = |name: &str| { let text: Handle = jni.ask(OBJECT_V, result, TOKEN, name, "()Ljava/lang/String;", &[]); if text.is_null() { "none".into() } else { jni.text(text) } };
    see(format!("signed in {} {}", get("getIdToken"), get("getEmail")));
    null_mut()
}
