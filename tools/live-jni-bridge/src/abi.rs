#![no_std]

//! Typed subset of the public C JNI ABI for the authored DroidBridge runner.
use core::ffi::{c_char, c_void};

pub const VERSION: i32 = 0x0001_0006;
pub const BOOT_CLASS: &[u8] = b"org/northloop/ddb/fixture/BootActivity\0";
pub const BRIDGE_NAME: &[u8] = b"nativeBridge\0";
pub const BRIDGE_SIG: &[u8] = b"(ILjava/lang/String;)I\0";
pub const LENGTH_NAME: &[u8] = b"length\0";
pub const LENGTH_SIG: &[u8] = b"()I\0";
pub type Handle = *mut c_void;
pub type BridgeFn = unsafe extern "system" fn(*mut Env, Handle, i32, Handle) -> i32;
pub type OnLoadFn = unsafe extern "system" fn(*mut Vm, Handle) -> i32;
type Find = unsafe extern "system" fn(*mut Env, *const c_char) -> Handle;
type Method = unsafe extern "system" fn(*mut Env, Handle, *const c_char, *const c_char) -> Handle;

#[repr(C)]
pub struct NativeMethod {
    pub name: *const c_char,
    pub signature: *const c_char,
    pub function: Handle,
}

#[repr(C)]
pub struct Env {
    pub slots: *const Native,
}

#[repr(C)]
pub struct Native {
    pub reserved: [Handle; 4],
    pub get_version: Option<unsafe extern "system" fn(*mut Env) -> i32>,
    pub slot5: Handle,
    pub find_class: Option<Find>,
    pub slots7_22: [Handle; 16],
    pub delete_local_ref: Option<unsafe extern "system" fn(*mut Env, Handle)>,
    pub slots24_30: [Handle; 7],
    pub get_object_class: Option<unsafe extern "system" fn(*mut Env, Handle) -> Handle>,
    pub is_instance_of: Option<unsafe extern "system" fn(*mut Env, Handle, Handle) -> u8>,
    pub get_method_id: Option<Method>,
    pub slots34_35: [Handle; 2],
    pub call_object_method_a: Option<unsafe extern "system" fn(*mut Env, Handle, Handle, *const c_void) -> Handle>,
    pub slots37_50: [Handle; 14],
    pub call_int_method_a: Option<unsafe extern "system" fn(*mut Env, Handle, Handle, *const c_void) -> i32>,
    pub slots52_112: [Handle; 61],
    pub get_static_method_id: Option<Method>,
    pub slots114_214: [Handle; 101],
    pub register_natives: Option<unsafe extern "system" fn(*mut Env, Handle, *const NativeMethod, i32) -> i32>,
    pub unregister_natives: Option<unsafe extern "system" fn(*mut Env, Handle) -> i32>,
    pub slots217_227: [Handle; 11],
    pub exception_check: Option<unsafe extern "system" fn(*mut Env) -> u8>,
}

#[repr(C)]
pub struct Vm {
    pub slots: *const Invoke,
}

#[repr(C)]
pub struct Invoke {
    pub unused: [Handle; 6],
    pub get_env: Option<unsafe extern "system" fn(*mut Vm, *mut Handle, i32) -> i32>,
}

const _: () = {
    use core::mem::{offset_of, size_of};
    const SLOT: usize = size_of::<Handle>();
    assert!(offset_of!(Native, get_version) == 4 * SLOT);
    assert!(offset_of!(Native, find_class) == 6 * SLOT);
    assert!(offset_of!(Native, delete_local_ref) == 23 * SLOT);
    assert!(offset_of!(Native, get_object_class) == 31 * SLOT);
    assert!(offset_of!(Native, is_instance_of) == 32 * SLOT);
    assert!(offset_of!(Native, call_object_method_a) == 36 * SLOT);
    assert!(offset_of!(Native, get_method_id) == 33 * SLOT);
    assert!(offset_of!(Native, call_int_method_a) == 51 * SLOT);
    assert!(offset_of!(Native, get_static_method_id) == 113 * SLOT);
    assert!(offset_of!(Native, register_natives) == 215 * SLOT);
    assert!(offset_of!(Native, unregister_natives) == 216 * SLOT);
    assert!(offset_of!(Native, exception_check) == 228 * SLOT);
    assert!(offset_of!(Invoke, get_env) == 6 * SLOT);
};

#[inline(always)]
pub unsafe fn env_for(vm: *mut Vm) -> Option<*mut Env> {
    let get = vm.as_ref()?.slots.as_ref()?.get_env?;
    let mut result = core::ptr::null_mut();
    (get(vm, &mut result, VERSION) == 0 && !result.is_null()).then_some(result.cast())
}

/// Caller keeps this table live and immutable for the returned borrow.
#[inline(always)]
pub unsafe fn table<'a>(env: *mut Env) -> Option<&'a Native> {
    env.as_ref()?.slots.as_ref()
}

/// Same-process C ABI table passed to the admitted guest module. These are
/// ARM64 function pointers; the host never sees or supplies these addresses.
#[repr(C)]
pub struct AssetCalls {
    pub from_java: extern "C" fn(Handle, Handle) -> Handle,
    pub open: unsafe extern "C" fn(Handle, *const c_char, i32) -> Handle,
    pub read: unsafe extern "C" fn(Handle, Handle, usize) -> i32,
    pub close: unsafe extern "C" fn(Handle),
    pub open_dir: unsafe extern "C" fn(Handle, *const c_char) -> Handle,
    pub next: unsafe extern "C" fn(Handle) -> *const c_char,
    pub rewind: extern "C" fn(Handle),
    pub close_dir: unsafe extern "C" fn(Handle),
}
pub type AssetProbeFn = unsafe extern "C" fn(*mut Env, Handle, *const AssetCalls) -> i32;
