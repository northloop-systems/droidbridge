//! What a game may do with Java objects, and what the bridge must refuse.
use crate::{jni::{number::*, Jni}, platform, see};
use ddb_fixture_jni::{Env, Handle, Native, VERSION};
use std::{ffi::c_void, ptr::null_mut, sync::atomic::Ordering};

fn table(jni: Jni) -> &'static Native {
    // SAFETY: The table lives as long as the game.
    unsafe { &*(*jni.0).slots }
}
fn global(jni: Jni, h: Handle) -> Handle {
    // SAFETY: The bridge checks the reference.
    unsafe { table(jni).new_global_ref.unwrap()(jni.0, h) }
}
fn drop_global(jni: Jni, h: Handle) {
    // SAFETY: As above.
    unsafe { table(jni).delete_global_ref.unwrap()(jni.0, h) }
}
fn push(jni: Jni, room: i32) -> i32 {
    // SAFETY: There is nothing to get wrong.
    unsafe { table(jni).push_local_frame.unwrap()(jni.0, room) }
}
fn pop(jni: Jni, result: Handle) -> Handle {
    // SAFETY: The bridge checks the reference.
    unsafe { table(jni).pop_local_frame.unwrap()(jni.0, result) }
}
/// Any function that takes one object.
fn with<R>(jni: Jni, function: Option<unsafe extern "system" fn(*mut Env, Handle) -> R>, h: Handle) -> R {
    // SAFETY: The bridge checks the reference.
    unsafe { function.unwrap()(jni.0, h) }
}

pub fn classes(jni: Jni) {
    let class = |name: &str| jni.class(name);
    // SAFETY: There is nothing to get wrong.
    unsafe {
        assert_eq!(table(jni).get_version.unwrap()(jni.0), VERSION);
        let mut machine = null_mut();
        assert_eq!(table(jni).get_java_vm.unwrap()(jni.0, &mut machine), 0);
        assert_eq!(machine, platform::MACHINE.load(Ordering::Relaxed));
        assert_eq!(table(jni).get_java_vm.unwrap()(jni.0, null_mut()), -1);
        assert!(table(jni).exception_occurred.unwrap()(jni.0).is_null());
        table(jni).exception_clear.unwrap()(jni.0);
    }
    assert_eq!(with(jni, table(jni).get_superclass, class("android/view/View")), class("java/lang/Object"));
    assert_eq!(with(jni, table(jni).get_superclass, class("java/lang/Object")), null_mut());
    assert_eq!(jni.class_of(class("android/view/View")), class("java/lang/Class"));
    let method = jni.method(class("java/lang/Object"), "getClass", "()Ljava/lang/Class;");
    assert_eq!(jni.call::<Handle>(OBJECT_V, null_mut(), method, &[]), class("java/lang/Class"));
    assert_eq!(jni.call::<Handle>(34, null_mut(), method, &[]), class("java/lang/Class"));
    assert_eq!(with(jni, table(jni).from_reflected_method, method), method);
    // SAFETY: As above.
    assert_eq!(unsafe { table(jni).to_reflected_method.unwrap()(jni.0, null_mut(), method, 0) }, method);
    assert_eq!(jni.ask::<Handle>(OBJECT_V, null_mut(), "java/lang/Class", "getClassLoader", "()Ljava/lang/ClassLoader;", &[]), class("java/lang/ClassLoader"));
    assert!(jni.ask::<Handle>(STATIC_OBJECT_V, null_mut(), "java/lang/Class", "forName", "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;", &[0; 3]).is_null());
    assert!(jni.method(class("java/lang/Object"), "unknown", "()V").is_null());
    assert!(jni.call::<Handle>(OBJECT_V, null_mut(), null_mut(), &[]).is_null());
    assert_eq!(with(jni, table(jni).unregister_natives, class("org/fmod/FMODAudioDevice")), 0);
    assert_eq!(with(jni, table(jni).unregister_natives, class("java/lang/Object")), -1);
    assert!(jni.objects(1, "java/lang/String").is_null());
    // What a function that does not exist answers.
    assert_eq!(jni.call::<usize>(129, null_mut(), null_mut(), &[]), 0);
    // The folder, the model and the scale of the display.
    let folder: Handle = jni.ask(OBJECT_V, null_mut(), "android/content/Context", "getCacheDir", "()Ljava/io/File;", &[]);
    assert_eq!(jni.class_of(folder), class("java/io/File"));
    let model = jni.method(class("android/os/Build"), "MODEL", "Ljava/lang/String;");
    assert_eq!(jni.text(jni.call(145, null_mut(), model, &[])), "DroidBridge");
    assert!(jni.call::<Handle>(OBJECT_V, null_mut(), model, &[]).is_null());
    for number in [135, 136, 137] { assert_eq!(jni.call::<f32>(number, null_mut(), null_mut(), &[]), 1.0); }
    assert!(jni.class_of(0x10 as Handle).is_null());
}

pub fn epic(jni: Jni) {
    const SDK: &str = "com/epicgames/mobile/eossdk/EOSSDK";
    let text = |name: &str| jni.text(jni.ask(STATIC_OBJECT_V, null_mut(), SDK, name, "()Ljava/lang/String;", &[]));
    assert_eq!([text("GetOSVersion"), text("GetSalesMarketIdentifier")], ["15", ""]);
    let verify = jni.method(jni.class(SDK), "verifyPlatformsOptions", "(Ljava/lang/String;)Z");
    assert_eq!([117, STATIC_BOOLEAN_V].map(|n| jni.call::<u8>(n, null_mut(), verify, &[0])), [1, 1]);
    assert_eq!(jni.ask::<u8>(STATIC_BOOLEAN_V, null_mut(), SDK, "GetEnabledForNextLaunch", "()Z", &[]), 0);
    assert!(jni.ask::<Handle>(STATIC_OBJECT_V, null_mut(), SDK, "GetValidDomains", "()Ljava/util/List;", &[]).is_null());
    assert!(!jni.method(jni.class("android/graphics/Rect"), "left", "I").is_null() && jni.method(jni.class("android/view/View"), "left", "I").is_null());
    let warning = jni.method(jni.class("com/epicgames/mobile/eossdk/EOSLog$Level"), "WARNING", "Lcom/epicgames/mobile/eossdk/EOSLog$Level;");
    assert_eq!(jni.call::<Handle>(145, null_mut(), warning, &[]), warning);
    assert_eq!(global(jni, warning), warning);
}

/// During a frame, as only then the game has arrays of its own.
pub fn references(jni: Jni) {
    // An array lives as long as anything refers to it.
    let array = jni.array(b"kept");
    assert_eq!(global(jni, array), array);
    assert_eq!(global(jni, array), array);
    jni.forget(array);
    drop_global(jni, array);
    assert_eq!(jni.data(array), b"kept");
    drop_global(jni, array);
    let next = jni.array(b"next");
    assert_eq!(next, array, "its place is free");
    // Frames end what was made in them, except the result.
    assert_eq!((push(jni, -1), push(jni, 16)), (-1, 0));
    let (inner, result) = (jni.array(b"inner"), jni.array(b"result"));
    assert_eq!(pop(jni, result), result);
    assert_eq!(jni.array(b"new"), inner);
    assert_eq!((jni.data(next), jni.data(result)), (b"next".to_vec(), b"result".to_vec()));
    assert!(pop(jni, null_mut()).is_null());
    for _ in 0..8 { assert_eq!(push(jni, 1), 0); }
    assert_eq!(push(jni, 1), -1);
    for _ in 0..8 { pop(jni, null_mut()); }
    // There are not that many, and none that large.
    let all: Vec<_> = (0..40).map(|_| jni.array(b"x")).collect();
    assert!(all[0..28].iter().all(|a| !a.is_null()) && all[39].is_null());
    assert!(jni.array(&[0; 65537]).is_null());
    for array in all { jni.forget(array); }
    for h in [jni.class("java/lang/String"), jni.string_utf(c"text")] { assert_eq!(global(jni, h), h); drop_global(jni, h); jni.forget(h); }
    assert!(global(jni, null_mut()).is_null());
    jni.forget(null_mut());
}

/// The way of the Play Games plugin after the sign-in, through arrays of arguments.
pub fn games(jni: Jni) {
    const HELP: &str = "com/unity3d/player/ReflectionHelper";
    const TASK: &str = "com/google/android/gms/tasks/Task";
    let a = |number: usize, object: Handle, class: &str, name: &str, args: &[i64]| {
        let method = jni.method(jni.class(class), name, "()V");
        assert!(!method.is_null(), "{class}.{name}");
        // SAFETY: All functions with an array of arguments have this type; the result is as large as a register.
        unsafe { std::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle, *const c_void) -> usize>(jni.function(number))(jni.0, object, method, args.as_ptr().cast()) }
    };
    let object = |object: Handle, class: &str, name: &str, args: &[i64]| a(OBJECT_A, object, class, name, args) as Handle;
    let int = |object: Handle, class: &str, name: &str| a(51, object, class, name, &[]) as i32;
    let activity: Handle = jni.call(145, null_mut(), jni.method(jni.class("com/unity3d/player/UnityPlayer"), "currentActivity", "x"), &[]);
    assert!(jni.is(activity, "com/unity3d/player/UnityPlayerActivity") && jni.is(activity, "java/lang/Object") && !jni.is(activity, "android/view/View"));
    let class = object(activity, "com/unity3d/player/UnityPlayerActivity", "getClass", &[]);
    assert_eq!(jni.text(object(class, "java/lang/Class", "getName", &[])), "com.unity3d.player.UnityPlayerActivity");
    assert!(object(activity, "java/lang/Class", "getName", &[]).is_null());
    // Reflection gives the same as a lookup.
    let (player, name) = (jni.class("com/google/android/gms/games/PlayersClient"), jni.string_utf(c"getCurrentPlayer"));
    assert_eq!(object(null_mut(), HELP, "getMethodID", &[player as i64, name as i64]), jni.method(player, "getCurrentPlayer", "()V"));
    let list = jni.class("java/util/ArrayList");
    let new = object(null_mut(), HELP, "getConstructorID", &[list as i64]);
    assert_eq!(new, jni.method(list, "<init>", "x"));
    assert_eq!(jni.text(object(null_mut(), HELP, "getFieldSignature", &[])), "Landroid/app/Activity;");
    // SAFETY: The bridge checks the class and the method.
    let made = unsafe { table(jni).new_object_a.unwrap()(jni.0, list, new, std::ptr::null()) };
    assert_eq!((jni.class_of(made), a(39, made, "java/util/ArrayList", "add", &[]) as u8), (list, 1));
    // Without a sign-in the player is there, but has no name.
    let client = object(null_mut(), "com/google/android/gms/games/Games", "getPlayersClient", &[]);
    let task = object(client, "com/google/android/gms/games/PlayersClient", "getCurrentPlayer", &[]);
    let player = object(task, TASK, "getResult", &[]);
    assert!(object(player, "com/google/android/gms/games/Player", "getDisplayName", &[]).is_null());
    let failed = object(client, "com/google/android/gms/games/PlayersClient", "load", &[]);
    assert_eq!([int(task, TASK, "isSuccessful"), int(failed, TASK, "isSuccessful"), int(task, TASK, "isCanceled")], [1, 0, 0]);
    let error = object(failed, TASK, "getException", &[]);
    assert!(jni.text(object(error, "com/google/android/gms/common/api/ApiException", "toString", &[])).ends_with("API_NOT_CONNECTED"));
    assert_eq!(int(error, "com/google/android/gms/common/api/ApiException", "getStatusCode"), 17);
    let ads = object(null_mut(), "com/ironsource/unity/androidbridge/LevelPlayBridge", "getInstance", &[]);
    assert!(object(ads, "com/ironsource/unity/androidbridge/LevelPlayBridge", "anything", &[]).is_null());
    // Only what fits a task is told, and only as often as there is room for.
    let listener = |key: i64| object(null_mut(), HELP, "newProxyInstance", &[0, key, jni.class("com/google/android/gms/tasks/OnCompleteListener") as i64]);
    for task in [task, failed] { for name in ["addOnSuccessListener", "addOnFailureListener", "addOnCompleteListener"] { a(63, task, TASK, name, &[listener(1) as i64]); } }
    a(63, task, TASK, "addOnCompleteListener", &[activity as i64]);
    for _ in 0..13 { a(63, task, TASK, "addOnCompleteListener", &[listener(2) as i64]); }
}

/// A thread with certificates, frames and references of its own.
pub fn worker(jni: Jni) {
    assert_eq!(jni.class("javax/net/ssl/X509TrustManager"), jni.class("javax/net/ssl/X509TrustManager"));
    crate::commands::certificates(jni);
    // SAFETY: There is nothing to get wrong.
    unsafe {
        assert_eq!(table(jni).get_version.unwrap()(jni.0), VERSION);
        let mut machine = null_mut();
        assert_eq!(table(jni).get_java_vm.unwrap()(jni.0, &mut machine), 0);
    }
    assert_eq!(push(jni, 1), 0);
    let (inner, result) = (jni.array(b"inner"), jni.array(b"result"));
    assert_eq!(global(jni, inner), inner);
    assert_eq!(pop(jni, result), result);
    assert_eq!((jni.data(inner), jni.data(result)), (b"inner".to_vec(), b"result".to_vec()));
    drop_global(jni, inner);
    jni.change(result, 1, b"xy");
    jni.change(result, 5, b"xy");
    jni.change(jni.string_utf(c"fixed"), 0, b"xy");
    assert_eq!((jni.data(result), jni.text(jni.string_utf(c"fixed")).as_str()), (b"rxyult".to_vec(), "fixed"));
    assert!(global(jni, 0x10 as Handle).is_null() && jni.same(result, result) && !jni.same(result, inner));
    assert!(jni.element(result, 0).is_null() && !jni.is(result, "java/lang/String") && jni.is(null_mut(), "javax/net/ssl/TrustManager"));
}

/// What ends the session.
pub fn refuse(jni: Jni, what: &str) {
    match what {
        "a global of nothing" => assert!(global(jni, 0x10 as Handle).is_null()),
        "a local of nothing" => jni.forget(0x10 as Handle),
        "the length of nothing" => assert_eq!(jni.length(0x10 as Handle), -1),
        "a string of nothing" => assert_eq!(with(jni, table(jni).get_string_length, 0x10 as Handle), -1),
        "a part of nothing" => jni.change(0x10 as Handle, 0, b"x"),
        "an array outside a frame" => assert!(jni.array(b"x").is_null()),
        "another thread" => {
            let env = jni.0 as usize;
            assert_eq!(std::thread::spawn(move || with(Jni(env as *mut Env), table(Jni(env as *mut Env)).get_array_length, null_mut())).join().unwrap(), -1);
            return;
        }
        // SAFETY: These end the program.
        "a fatal error" => unsafe { table(jni).fatal_error.unwrap()(jni.0, c"as the game says".as_ptr()) },
        "an exception" => {
            jni.forget(0x10 as Handle);
            // SAFETY: As above.
            unsafe { table(jni).exception_clear.unwrap()(jni.0) }
        }
        other => panic!("{other}"),
    }
    assert!(jni.failing());
    see("refused");
}
