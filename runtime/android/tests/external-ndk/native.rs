#![no_std]
use core::{ffi::{c_char, c_void}, sync::atomic::{AtomicI32, Ordering}};
use ddb_fixture_jni::{self as abi, Env, Handle, NativeMethod, Vm};

static STATE: AtomicI32 = AtomicI32::new(17);

extern "C" {
    fn ALooper_forThread() -> Handle;
    fn ALooper_prepare(opts: i32) -> Handle;
    fn ALooper_acquire(looper: Handle);
    fn ALooper_release(looper: Handle);
    fn ALooper_wake(looper: Handle);
    fn ALooper_addFd(looper: Handle, fd: i32, ident: i32, events: i32,
        callback: Option<unsafe extern "C" fn(i32, i32, Handle) -> i32>, data: Handle) -> i32;
    fn ALooper_removeFd(looper: Handle, fd: i32) -> i32;
    fn ALooper_pollOnce(timeout: i32, fd: *mut i32, events: *mut i32, data: *mut Handle) -> i32;
    fn eventfd(initial: u32, flags: i32) -> i32;
    fn read(fd: i32, buffer: Handle, size: usize) -> isize;
    fn close(fd: i32) -> i32;
    fn write(fd: i32, buffer: *const c_void, size: usize) -> isize;
    fn pthread_create(thread: *mut usize, attr: Handle, start: unsafe extern "C" fn(Handle) -> Handle, data: Handle) -> i32;
    fn pthread_join(thread: usize, data: *mut Handle) -> i32;
    fn external_color_transform(value: i32, density: i32, orientation: i32) -> i32;
    fn AConfiguration_new() -> *mut c_void;
    fn AConfiguration_delete(config: *mut c_void);
    fn AConfiguration_setDensity(config: *mut c_void, density: i32);
    fn AConfiguration_setOrientation(config: *mut c_void, orientation: i32);
    fn AConfiguration_getDensity(config: *mut c_void) -> i32;
    fn AConfiguration_getOrientation(config: *mut c_void) -> i32;
    fn __android_log_write(priority: i32, tag: *const c_char, text: *const c_char) -> i32;
}

unsafe extern "C" fn drain(fd: i32, events: i32, data: Handle) -> i32 {
    let mut value = 0u64;
    if events & 1 != 0 && read(fd, (&mut value as *mut u64).cast(), 8) == 8 {
        *(data.cast::<u64>()) = value;
    }
    0
}
unsafe extern "C" fn wake_owner(parent: Handle) -> Handle {
    if !ALooper_forThread().is_null() { return core::ptr::null_mut(); }
    let mine = ALooper_prepare(0);
    if mine == parent || mine.is_null() { return core::ptr::null_mut(); }
    ALooper_wake(parent);
    ALooper_release(parent);
    mine
}
unsafe fn looper_contract() -> bool {
    let looper = ALooper_prepare(1);
    if looper.is_null() || ALooper_forThread() != looper || ALooper_prepare(1) != looper { return false; }
    let poll = |ms| ALooper_pollOnce(ms, core::ptr::null_mut(), core::ptr::null_mut(), core::ptr::null_mut());
    if poll(0) != -3 { return false; }
    let a = eventfd(1, 0x80000 | 0x800);
    let b = eventfd(2, 0x80000 | 0x800);
    if a < 0 || b < 0 { return false; }
    let mut called = 0u64;
    let (mut fd, mut events, mut data) = (-1, 0, core::ptr::null_mut());
    let tag = 0x345usize as Handle;
    if ALooper_addFd(looper, a, 27, 1, None, tag) != 1
        || ALooper_addFd(looper, b, -2, 1, Some(drain), (&mut called as *mut u64).cast()) != 1
        || ALooper_pollOnce(100, &mut fd, &mut events, &mut data) != 27
        || fd != a || events & 1 == 0 || data != tag || called != 2
        || ALooper_removeFd(looper, b) != 0
    { return false; }
    if ALooper_removeFd(looper, a) != 1 || ALooper_removeFd(looper, a) != 0 { return false; }
    ALooper_wake(looper);
    if poll(0) != -1 || poll(0) != -3 { return false; }
    // Exercise a true second native thread and an asynchronous eventfd wake.
    let mut worker = 0usize;
    let mut retired = core::ptr::null_mut();
    ALooper_acquire(looper);
    if pthread_create(&mut worker, core::ptr::null_mut(), wake_owner, looper) != 0
        || poll(1000) != -1 || pthread_join(worker, &mut retired) != 0
        || retired.is_null() || ALooper_addFd(retired, a, 0, 1, None, core::ptr::null_mut()) != -1
    { return false; }
    // A subsequent event triggers only its own callback; zero return removes it.
    called = 0;
    let one = 1u64;
    if ALooper_addFd(looper, b, -2, 1, Some(drain), (&mut called as *mut u64).cast()) != 1
        || write(b, (&one as *const u64).cast(), 8) != 8 || poll(100) != -2 || called != 1 || poll(0) != -3
    { return false; }
    close(a); close(b);
    true
}

unsafe extern "system" fn sample(_: *mut Env, _: Handle) -> i32 {
    STATE.load(Ordering::Relaxed)
}

unsafe extern "system" fn advance(_: *mut Env, _: Handle, value: i32) -> i32 {
    if !(0..=0x00ff_ffff).contains(&value) {
        return -1;
    }
    let config = AConfiguration_new();
    if config.is_null() {
        return -2;
    }
    let want_density = (value & 255) + 100;
    let want_orientation = ((value >> 8) & 1) + 1;
    AConfiguration_setDensity(config, want_density);
    AConfiguration_setOrientation(config, want_orientation);
    let density = AConfiguration_getDensity(config);
    let orientation = AConfiguration_getOrientation(config);
    AConfiguration_delete(config);
    if density != want_density || orientation != want_orientation
        || AConfiguration_getDensity(config) != -1
    {
        return -3;
    }
    if !looper_contract() { return -5; }
    if __android_log_write(4, c"DDB-external-ndk".as_ptr(), c"native Looper poll/callback/thread wake accepted".as_ptr()) <= 0 { return -6; }
    let next = external_color_transform(value, density, orientation);
    if next < 0 || __android_log_write(4, c"DDB-external-ndk".as_ptr(),
            c"native helper and configuration accepted".as_ptr()) <= 0
    {
        return -4;
    }
    STATE.store(next, Ordering::Relaxed);
    next
}

unsafe extern "system" fn reset(_: *mut Env, _: Handle) {
    STATE.store(17, Ordering::Relaxed);
}

#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut Vm, _: Handle) -> i32 {
    let Some(env) = abi::env_for(vm) else { return -1; };
    let Some(table) = abi::table(env) else { return -1; };
    let (Some(find), Some(register)) = (table.find_class, table.register_natives) else { return -1; };
    let class = find(env, c"dev/ddb/external/NativeActivity".as_ptr());
    if class.is_null() { return -1; }
    let methods = [
        NativeMethod { name: c"sample".as_ptr(), signature: c"()I".as_ptr(), function: sample as Handle },
        NativeMethod { name: c"advance".as_ptr(), signature: c"(I)I".as_ptr(), function: advance as Handle },
        NativeMethod { name: c"reset".as_ptr(), signature: c"()V".as_ptr(), function: reset as Handle },
    ];
    if register(env, class, methods.as_ptr(), 3) == 0 { abi::VERSION } else { -1 }
}
