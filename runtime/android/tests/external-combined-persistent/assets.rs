#![no_std]
use core::{ffi::{c_char,c_void}, ptr, sync::atomic::{AtomicUsize, Ordering}};
use ddb_fixture_jni::{self as abi, Env, Handle, NativeMethod, Vm};
extern "C" {
    fn pthread_create(thread: *mut usize, attr: Handle, entry: unsafe extern "C" fn(Handle)->Handle, data: Handle)->i32;
    fn pthread_join(thread: usize, result: *mut Handle)->i32;
    fn AAssetManager_fromJava(env: *mut Env, asset: Handle) -> Handle;
    fn AAssetManager_open(manager: Handle, name: *const c_char, mode: i32) -> Handle;
    fn AAssetManager_openDir(manager: Handle, name: *const c_char) -> Handle;
    fn AAssetDir_getNextFileName(dir: Handle) -> *const c_char;
    fn AAssetDir_rewind(dir: Handle);
    fn AAsset_getLength64(asset: Handle) -> i64;
    fn AAsset_getRemainingLength64(asset: Handle) -> i64;
    fn AAsset_seek64(asset: Handle, offset: i64, whence: i32) -> i64;
    fn AAsset_read(asset: Handle, out: *mut c_void, count: usize) -> i32;
}
static COLOR: core::sync::atomic::AtomicI32 = core::sync::atomic::AtomicI32::new(-1);
static PREVIOUS_MANAGER: AtomicUsize = AtomicUsize::new(0);
static PREVIOUS_FILE: AtomicUsize = AtomicUsize::new(0);
static PREVIOUS_DIR: AtomicUsize = AtomicUsize::new(0);
unsafe fn equal_name(name: *const c_char, expected: &[u8]) -> bool {
    if name.is_null() { return false; }
    for (offset, byte) in expected.iter().enumerate() {
        if *name.add(offset) as u8 != *byte { return false; }
    }
    true
}
#[repr(C)]
struct ForeignAsset { env: *mut Env, object: Handle, denied: bool }
unsafe extern "C" fn foreign_asset(data: Handle)->Handle {
    let state=&mut *data.cast::<ForeignAsset>();
    state.denied=AAssetManager_fromJava(state.env,state.object).is_null();
    ptr::null_mut()
}
unsafe fn verify_foreign_asset(env: *mut Env, object: Handle)->bool {
    let mut state=ForeignAsset{env,object,denied:false};
    let mut worker=0usize;
    pthread_create(&mut worker,ptr::null_mut(),foreign_asset,ptr::addr_of_mut!(state).cast())==0
        && pthread_join(worker,ptr::null_mut())==0 && state.denied
}
unsafe extern "system" fn read_impl(env: *mut Env, _: Handle, object: Handle) -> i32 {
    if !AAssetManager_fromJava(env, ptr::null_mut()).is_null()
        || !AAssetManager_fromJava(ptr::null_mut(), object).is_null() { return -1; }
    if !verify_foreign_asset(env,object) { return -9; }
    let manager = AAssetManager_fromJava(env, object);
    if manager.is_null() || manager.addr() == PREVIOUS_MANAGER.load(Ordering::Relaxed) { return -2; }
    let file = AAssetManager_open(manager, c"fixture/color.bin".as_ptr(), 2);
    let dir = AAssetManager_openDir(manager, c"fixture".as_ptr());
    if file.is_null() || dir.is_null() { return -3; }
    if AAsset_getLength64(file) != 3 || AAsset_getRemainingLength64(file) != 3 { return -4; }
    let mut data = [0u8; 3];
    if AAsset_read(file, data.as_mut_ptr().cast(), 1) != 1 || AAsset_getRemainingLength64(file) != 2
        || AAsset_seek64(file, 1, 0) != 1
        || AAsset_read(file, data[1..].as_mut_ptr().cast(), 2) != 2
        || AAsset_read(file, data.as_mut_ptr().cast(), 1) != 0
        || AAsset_getRemainingLength64(file) != 0 { return -5; }
    if !equal_name(AAssetDir_getNextFileName(dir), b"color.bin\0")
        || !equal_name(AAssetDir_getNextFileName(dir), b"marker.txt\0")
        || !AAssetDir_getNextFileName(dir).is_null() { return -6; }
    AAssetDir_rewind(dir);
    if !equal_name(AAssetDir_getNextFileName(dir), b"color.bin\0") { return -7; }
    if !AAssetManager_open(manager, c"../outside".as_ptr(), 2).is_null() { return -8; }
    // Deliberately leave both handles open: trusted scope end must close the
    // verified broker handles and invalidate all three guest capabilities.
    PREVIOUS_MANAGER.store(manager.addr(), Ordering::Relaxed);
    PREVIOUS_FILE.store(file.addr(), Ordering::Relaxed);
    PREVIOUS_DIR.store(dir.addr(), Ordering::Relaxed);
    ((data[0] as i32) << 16) | ((data[1] as i32) << 8) | data[2] as i32
}
unsafe extern "system" fn stale(_: *mut Env, _: Handle) -> i32 {
    let manager: Handle = ptr::without_provenance_mut(PREVIOUS_MANAGER.load(Ordering::Relaxed));
    let file: Handle = ptr::without_provenance_mut(PREVIOUS_FILE.load(Ordering::Relaxed));
    let dir: Handle = ptr::without_provenance_mut(PREVIOUS_DIR.load(Ordering::Relaxed));
    let mut byte = 0u8;
    i32::from(!manager.is_null() && !file.is_null() && !dir.is_null()
        && AAssetManager_open(manager, c"fixture/color.bin".as_ptr(), 2).is_null()
        && AAsset_read(file, (&mut byte as *mut u8).cast(), 1) == -1
        && AAsset_getLength64(file) == -1 && AAssetDir_getNextFileName(dir).is_null())
}

unsafe extern "system" fn read_void(env: *mut Env, this: Handle, object: Handle) {
    COLOR.store(read_impl(env, this, object), Ordering::Relaxed);
}
unsafe extern "system" fn color(_: *mut Env, _: Handle) -> i32 {
    COLOR.load(Ordering::Relaxed)
}
#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut Vm, _: Handle) -> i32 {
    let Some(env) = abi::env_for(vm) else { return -1; };
    let Some(table) = abi::table(env) else { return -1; };
    let (Some(find), Some(register)) = (table.find_class, table.register_natives) else { return -1; };
    let owner = find(env, c"dev/ddb/external/NativeAssets".as_ptr());
    if owner.is_null() { return -1; }
    let methods = [
        NativeMethod { name: c"readVoid".as_ptr(), signature: c"(Landroid/content/res/AssetManager;)V".as_ptr(), function: read_void as Handle },
        NativeMethod { name: c"color".as_ptr(), signature: c"()I".as_ptr(), function: color as Handle },
        NativeMethod { name: c"stale".as_ptr(), signature: c"()I".as_ptr(), function: stale as Handle },
    ];
    if register(env, owner, methods.as_ptr(), methods.len() as i32) == 0 { abi::VERSION } else { -1 }
}
