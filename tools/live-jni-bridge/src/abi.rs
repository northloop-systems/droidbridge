#![no_std]

//! Typed subset of the public C JNI ABI for the authored DroidBridge runner.
use core::ffi::{c_char, c_void};

pub const VERSION: i32 = 0x0001_0006;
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
    pub slots7_20: [Handle; 14],
    pub new_global_ref: Option<unsafe extern "system" fn(*mut Env, Handle) -> Handle>,
    pub delete_global_ref: Option<unsafe extern "system" fn(*mut Env, Handle)>,
    pub delete_local_ref: Option<unsafe extern "system" fn(*mut Env, Handle)>,
    pub is_same_object: Option<unsafe extern "system" fn(*mut Env, Handle, Handle) -> u8>,
    pub slots25_30: [Handle; 6],
    pub get_object_class: Option<unsafe extern "system" fn(*mut Env, Handle) -> Handle>,
    pub is_instance_of: Option<unsafe extern "system" fn(*mut Env, Handle, Handle) -> u8>,
    pub get_method_id: Option<Method>,
    pub slots34_35: [Handle; 2],
    pub call_object_method_a: Option<unsafe extern "system" fn(*mut Env, Handle, Handle, *const c_void) -> Handle>,
    pub slots37_50: [Handle; 14],
    pub call_int_method_a: Option<unsafe extern "system" fn(*mut Env, Handle, Handle, *const c_void) -> i32>,
    pub slots52_53: [Handle; 2],
    pub call_long_method_a: Option<unsafe extern "system" fn(*mut Env, Handle, Handle, *const c_void) -> i64>,
    pub slots55_62: [Handle; 8],
    pub call_void_method_a: Option<unsafe extern "system" fn(*mut Env, Handle, Handle, *const c_void)>,
    pub slots64_112: [Handle; 49],
    pub get_static_method_id: Option<Method>,
    pub slots114_118: [Handle; 5],
    pub call_static_boolean_method_a: Option<unsafe extern "system" fn(*mut Env, Handle, Handle, *const c_void) -> u8>,
    pub slots120_162: [Handle; 43],
    pub new_string: Option<unsafe extern "system" fn(*mut Env, *const u16, i32) -> Handle>,
    pub get_string_length: Option<unsafe extern "system" fn(*mut Env, Handle) -> i32>,
    pub get_string_chars: Option<unsafe extern "system" fn(*mut Env, Handle, *mut u8) -> *const u16>,
    pub release_string_chars: Option<unsafe extern "system" fn(*mut Env, Handle, *const u16)>,
    pub new_string_utf: Option<unsafe extern "system" fn(*mut Env, *const c_char) -> Handle>,
    pub get_string_utf_length: Option<unsafe extern "system" fn(*mut Env, Handle) -> i32>,
    pub get_string_utf_chars: Option<unsafe extern "system" fn(*mut Env, Handle, *mut u8) -> *const c_char>,
    pub release_string_utf_chars: Option<unsafe extern "system" fn(*mut Env, Handle, *const c_char)>,
    pub get_array_length: Option<unsafe extern "system" fn(*mut Env, Handle) -> i32>,
    pub slot172: Handle,
    pub get_object_array_element: Option<unsafe extern "system" fn(*mut Env, Handle, i32) -> Handle>,
    pub slots174_175: [Handle; 2],
    pub new_byte_array: Option<unsafe extern "system" fn(*mut Env, i32) -> Handle>,
    pub slots177_178: [Handle; 2],
    pub new_int_array: Option<unsafe extern "system" fn(*mut Env, i32) -> Handle>,
    pub slots180_199: [Handle; 20],
    pub get_byte_array_region: Option<unsafe extern "system" fn(*mut Env, Handle, i32, i32, *mut i8)>,
    pub slots201_202: [Handle; 2],
    pub get_int_array_region: Option<unsafe extern "system" fn(*mut Env, Handle, i32, i32, *mut i32)>,
    pub slots204_207: [Handle; 4],
    pub set_byte_array_region: Option<unsafe extern "system" fn(*mut Env, Handle, i32, i32, *const i8)>,
    pub slots209_210: [Handle; 2],
    pub set_int_array_region: Option<unsafe extern "system" fn(*mut Env, Handle, i32, i32, *const i32)>,
    pub slots212_214: [Handle; 3],
    pub register_natives: Option<unsafe extern "system" fn(*mut Env, Handle, *const NativeMethod, i32) -> i32>,
    pub unregister_natives: Option<unsafe extern "system" fn(*mut Env, Handle) -> i32>,
    pub slots217_218: [Handle; 2],
    pub get_java_vm: Option<unsafe extern "system" fn(*mut Env, *mut *mut Vm) -> i32>,
    pub slots220_227: [Handle; 8],
    pub exception_check: Option<unsafe extern "system" fn(*mut Env) -> u8>,
}

impl Native {
    /// Restricted JNI workers intentionally expose only explicitly supported
    /// entries; all other slots remain unavailable.
    pub const fn empty() -> Self {
        Self {
            reserved: [core::ptr::null_mut(); 4],
            get_version: None,
            slot5: core::ptr::null_mut(),
            find_class: None,
            slots7_20: [core::ptr::null_mut(); 14],
            new_global_ref: None,
            delete_global_ref: None,
            delete_local_ref: None,
            is_same_object: None,
            slots25_30: [core::ptr::null_mut(); 6],
            get_object_class: None,
            is_instance_of: None,
            get_method_id: None,
            slots34_35: [core::ptr::null_mut(); 2],
            call_object_method_a: None,
            slots37_50: [core::ptr::null_mut(); 14],
            call_int_method_a: None,
            slots52_53: [core::ptr::null_mut(); 2],
            call_long_method_a: None,
            slots55_62: [core::ptr::null_mut(); 8],
            call_void_method_a: None,
            slots64_112: [core::ptr::null_mut(); 49],
            get_static_method_id: None,
            slots114_118: [core::ptr::null_mut(); 5],
            call_static_boolean_method_a: None,
            slots120_162: [core::ptr::null_mut(); 43],
            new_string: None,
            get_string_length: None,
            get_string_chars: None,
            release_string_chars: None,
            new_string_utf: None,
            get_string_utf_length: None,
            get_string_utf_chars: None,
            release_string_utf_chars: None,
            get_array_length: None,
            slot172: core::ptr::null_mut(),
            get_object_array_element: None,
            slots174_175: [core::ptr::null_mut(); 2],
            new_byte_array: None,
            slots177_178: [core::ptr::null_mut(); 2],
            new_int_array: None,
            slots180_199: [core::ptr::null_mut(); 20],
            get_byte_array_region: None,
            slots201_202: [core::ptr::null_mut(); 2],
            get_int_array_region: None,
            slots204_207: [core::ptr::null_mut(); 4],
            set_byte_array_region: None,
            slots209_210: [core::ptr::null_mut(); 2],
            set_int_array_region: None,
            slots212_214: [core::ptr::null_mut(); 3],
            register_natives: None,
            unregister_natives: None,
            slots217_218: [core::ptr::null_mut(); 2],
            get_java_vm: None,
            slots220_227: [core::ptr::null_mut(); 8],
            exception_check: None,
        }
    }
}


#[repr(C)]
pub struct Vm {
    pub slots: *const Invoke,
}

#[repr(C)]
pub struct Invoke {
    pub reserved: [Handle; 3],
    pub destroy_vm: Option<unsafe extern "system" fn(*mut Vm) -> i32>,
    pub attach_current_thread: Option<unsafe extern "system" fn(*mut Vm, *mut Handle, Handle) -> i32>,
    pub detach_current_thread: Option<unsafe extern "system" fn(*mut Vm) -> i32>,
    pub get_env: Option<unsafe extern "system" fn(*mut Vm, *mut Handle, i32) -> i32>,
    pub attach_current_thread_as_daemon: Option<unsafe extern "system" fn(*mut Vm, *mut Handle, Handle) -> i32>,
}

const _: () = {
    use core::mem::{offset_of, size_of};
    const SLOT: usize = size_of::<Handle>();
    assert!(offset_of!(Native, get_version) == 4 * SLOT);
    assert!(offset_of!(Native, find_class) == 6 * SLOT);
    assert!(offset_of!(Native, new_global_ref) == 21 * SLOT);
    assert!(offset_of!(Native, delete_global_ref) == 22 * SLOT);
    assert!(offset_of!(Native, is_same_object) == 24 * SLOT);
    assert!(offset_of!(Native, get_array_length) == 171 * SLOT);
    assert!(offset_of!(Native, get_object_array_element) == 173 * SLOT);
    assert!(offset_of!(Native, new_byte_array) == 176 * SLOT);
    assert!(offset_of!(Native, new_int_array) == 179 * SLOT);
    assert!(offset_of!(Native, get_byte_array_region) == 200 * SLOT);
    assert!(offset_of!(Native, get_int_array_region) == 203 * SLOT);
    assert!(offset_of!(Native, set_byte_array_region) == 208 * SLOT);
    assert!(offset_of!(Native, set_int_array_region) == 211 * SLOT);
    assert!(offset_of!(Native, delete_local_ref) == 23 * SLOT);
    assert!(offset_of!(Native, get_object_class) == 31 * SLOT);
    assert!(offset_of!(Native, is_instance_of) == 32 * SLOT);
    assert!(offset_of!(Native, call_object_method_a) == 36 * SLOT);
    assert!(offset_of!(Native, get_method_id) == 33 * SLOT);
    assert!(offset_of!(Native, call_int_method_a) == 51 * SLOT);
    assert!(offset_of!(Native, call_long_method_a) == 54 * SLOT);
    assert!(offset_of!(Native, call_void_method_a) == 63 * SLOT);
    assert!(offset_of!(Native, get_static_method_id) == 113 * SLOT);
    assert!(offset_of!(Native, call_static_boolean_method_a) == 119 * SLOT);
    assert!(offset_of!(Native, new_string) == 163 * SLOT);
    assert!(offset_of!(Native, new_string_utf) == 167 * SLOT);
    assert!(offset_of!(Native, get_string_length) == 164 * SLOT);
    assert!(offset_of!(Native, get_string_chars) == 165 * SLOT);
    assert!(offset_of!(Native, release_string_chars) == 166 * SLOT);
    assert!(offset_of!(Native, get_string_utf_length) == 168 * SLOT);
    assert!(offset_of!(Native, get_string_utf_chars) == 169 * SLOT);
    assert!(offset_of!(Native, release_string_utf_chars) == 170 * SLOT);
    assert!(offset_of!(Native, register_natives) == 215 * SLOT);
    assert!(offset_of!(Native, unregister_natives) == 216 * SLOT);
    assert!(offset_of!(Native, get_java_vm) == 219 * SLOT);
    assert!(offset_of!(Native, exception_check) == 228 * SLOT);
    assert!(offset_of!(Invoke, attach_current_thread) == 4 * SLOT);
    assert!(offset_of!(Invoke, detach_current_thread) == 5 * SLOT);
    assert!(offset_of!(Invoke, get_env) == 6 * SLOT);
    assert!(offset_of!(Invoke, attach_current_thread_as_daemon) == 7 * SLOT);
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

pub fn valid_identifier(name: &[u8]) -> bool {
    !name.is_empty() && name.len() <= 64
        && (name[0].is_ascii_alphabetic() || matches!(name[0], b'_' | b'$'))
        && name.iter().all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$'))
}

pub fn valid_class(name: &[u8]) -> bool {
    !name.is_empty() && name.len() <= 240 && name.contains(&b'/')
        && name.split(|&c| c == b'/').all(valid_identifier)
}

/// Fixed, audited signatures with distinct typed trampolines. A declaration
/// table may contain at most one method for each signature (no overloads).
pub const DESCRIPTORS: [&[u8]; 4] = [BRIDGE_SIG, b"()I\0", b"(I)I\0", b"()V\0"];
pub type NoArgIntFn = unsafe extern "system" fn(*mut Env, Handle) -> i32;
pub type IntFn = unsafe extern "system" fn(*mut Env, Handle, i32) -> i32;
pub type NoArgVoidFn = unsafe extern "system" fn(*mut Env, Handle);
pub const MAX_RECORDS: usize = DESCRIPTORS.len();

pub mod general;
