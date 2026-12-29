//! A pretend game. The bridge loads it as the app's own library, as the Android
//! libraries that the bridge expects, and as an app's patch. It behaves like Unity
//! and does what the test says, one command at a time. What it sees goes to the file /tmp/seen.
mod commands;
mod engine;
mod jni;
mod objects;
mod platform;
mod types;

use ddb_fixture_jni::{Env, Handle, Vm, VERSION};
use jni::Jni;
use std::{fs::File, io::Write, ptr::null_mut, sync::Mutex};

/// For the test.
fn see(text: impl std::fmt::Display) {
    let line = format!("{text}\n");
    File::options().create(true).append(true).open("/tmp/seen").unwrap().write_all(line.as_bytes()).unwrap();
}

/// Commands that wait for the next frame.
static LATER: Mutex<Vec<String>> = Mutex::new(Vec::new());

unsafe extern "system" fn check(env: *mut Env, _: Handle, command: Handle) {
    let command = String::from_utf16(&Jni(env).units(command)).unwrap();
    match command.strip_prefix("later ") {
        Some(command) => LATER.lock().unwrap().push(command.into()),
        None => commands::run(Jni(env), &command),
    }
}
unsafe extern "system" fn init(env: *mut Env, _: Handle, activity: Handle) {
    assert_eq!(["android/app/Activity", "android/content/Context", "android/view/View"].map(|class| Jni(env).is(activity, class)), [true, true, false]);
    see("initJni");
}
unsafe extern "system" fn render(env: *mut Env, _: Handle) -> u8 {
    let commands = std::mem::take(&mut *LATER.lock().unwrap());
    for command in commands { commands::run(Jni(env), &command); }
    1
}
unsafe extern "system" fn surface(_: *mut Env, _: Handle, number: i32, surface: Handle) { see(format!("surface {number} {}", !surface.is_null())); }

#[no_mangle]
extern "system" fn JNI_OnLoad(vm: *mut Vm, _: Handle) -> i32 {
    // SAFETY: The bridge gives a machine that lives as long as the game.
    let env = unsafe { ddb_fixture_jni::env_for(vm) }.unwrap();
    if !platform::MACHINE.swap(vm, std::sync::atomic::Ordering::Relaxed).is_null() { see("started again"); return VERSION; }
    if std::path::Path::new("/fixture/types").exists() { types::register(Jni(env)); return VERSION; }
    assert_eq!(Jni(env).register("org/example/Game", &[(c"check", c"(Ljava/lang/String;)V", check as Handle)]), 0);
    VERSION
}

/// What UnityPlayer registers once it runs.
fn register(jni: Jni) {
    let player = [
        (c"initJni", c"(Landroid/content/Context;)V", init as Handle),
        (c"nativeRender", c"()Z", render as Handle),
        (c"nativeRecreateGfxState", c"(ILandroid/view/Surface;)V", surface as Handle),
        (c"nativeInjectEvent", c"(Landroid/view/InputEvent;I)Z", commands::event as Handle),
        (c"nativeSetInputString", c"(Ljava/lang/String;)V", commands::field_text as Handle),
        (c"nativeSetInputSelection", c"(II)V", commands::field_selection as Handle),
        (c"nativeSetKeyboardIsVisible", c"(Z)V", commands::field_visible as Handle),
        (c"nativeSoftInputClosed", c"()V", commands::field_closed as Handle),
        (c"nativeSoftInputCanceled", c"()V", commands::field_canceled as Handle),
    ];
    assert_eq!(jni.register("com/unity3d/player/UnityPlayer", &player), 0);
    assert_eq!(jni.register("bitter/jnibridge/JNIBridge", &[(c"invoke", c"(JLjava/lang/Class;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;", commands::invoke as Handle)]), 0);
    assert_eq!(jni.register("com/unity3d/player/UnityCoreAssetPacksStatusCallbacks", &[(c"nativeStatusQueryResult", c"(Ljava/lang/String;II)V", commands::pack_state as Handle)]), 0);
    assert_eq!(jni.register("com/unity3d/player/ReflectionHelper", &[(c"nativeProxyInvoke", c"(JLjava/lang/String;[Ljava/lang/Object;)Ljava/lang/Object;", commands::callback as Handle)]), 0);
    assert_eq!(jni.register("org/fmod/FMODAudioDevice", &[(c"fmodGetInfo", c"(I)I", platform::mixer_info as Handle), (c"fmodProcess", c"(Ljava/nio/ByteBuffer;)I", platform::mix as Handle)]), 0);
    // A class that the bridge does not know.
    assert_eq!(jni.class("org/example/Unknown"), null_mut());
}
