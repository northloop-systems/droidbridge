#![no_std]

//! The part of the public C JNI ABI that both sides of the bridge use.
use core::ffi::{c_char, c_void};

pub const VERSION: i32 = 0x0001_0006;
pub type Handle = *mut c_void;
pub type OnLoadFn = unsafe extern "system" fn(*mut Vm, Handle) -> i32;
type OnObject<R> = unsafe extern "system" fn(*mut Env, Handle) -> R;
/// The signature or type of a member follows its name.
type Lookup = unsafe extern "system" fn(*mut Env, Handle, *const c_char, *const c_char) -> Handle;
/// Each kind of call has three functions: with the arguments after these, with a
/// `va_list` and with an array.
type Call<R> = unsafe extern "system" fn(*mut Env, Handle, Handle) -> R;
type CallV<R> = unsafe extern "system" fn(*mut Env, Handle, Handle, Handle) -> R;
type CallA<R> = unsafe extern "system" fn(*mut Env, Handle, Handle, *const c_void) -> R;
type GetRegion<T> = unsafe extern "system" fn(*mut Env, Handle, i32, i32, *mut T);
type SetRegion<T> = unsafe extern "system" fn(*mut Env, Handle, i32, i32, *const T);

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

/// The functions of JNI, in the order of its specification.
#[repr(C)]
pub struct Native {
    unused0: [Handle; 4],
    pub get_version: Option<unsafe extern "system" fn(*mut Env) -> i32>,
    unused5: [Handle; 1],
    pub find_class: Option<unsafe extern "system" fn(*mut Env, *const c_char) -> Handle>,
    pub from_reflected_method: Option<OnObject<Handle>>,
    pub from_reflected_field: Option<OnObject<Handle>>,
    pub to_reflected_method: Option<unsafe extern "system" fn(*mut Env, Handle, Handle, u8) -> Handle>,
    pub get_superclass: Option<OnObject<Handle>>,
    unused11: [Handle; 4],
    pub exception_occurred: Option<unsafe extern "system" fn(*mut Env) -> Handle>,
    unused16: [Handle; 1],
    pub exception_clear: Option<unsafe extern "system" fn(*mut Env)>,
    pub fatal_error: Option<unsafe extern "system" fn(*mut Env, *const c_char) -> !>,
    pub push_local_frame: Option<unsafe extern "system" fn(*mut Env, i32) -> i32>,
    pub pop_local_frame: Option<OnObject<Handle>>,
    pub new_global_ref: Option<OnObject<Handle>>,
    pub delete_global_ref: Option<OnObject<()>>,
    pub delete_local_ref: Option<OnObject<()>>,
    pub is_same_object: Option<unsafe extern "system" fn(*mut Env, Handle, Handle) -> u8>,
    unused25: [Handle; 4],
    pub new_object_v: Option<CallV<Handle>>,
    pub new_object_a: Option<CallA<Handle>>,
    pub get_object_class: Option<OnObject<Handle>>,
    pub is_instance_of: Option<unsafe extern "system" fn(*mut Env, Handle, Handle) -> u8>,
    pub get_method_id: Option<Lookup>,
    pub call_object_method: Option<Call<Handle>>,
    pub call_object_method_v: Option<CallV<Handle>>,
    pub call_object_method_a: Option<CallA<Handle>>,
    unused37: [Handle; 2],
    pub call_boolean_method_a: Option<CallA<u8>>,
    unused40: [Handle; 10],
    pub call_int_method_v: Option<CallV<i32>>,
    pub call_int_method_a: Option<CallA<i32>>,
    unused52: [Handle; 1],
    pub call_long_method_v: Option<CallV<i64>>,
    pub call_long_method_a: Option<CallA<i64>>,
    unused55: [Handle; 1],
    pub call_float_method_v: Option<CallV<f32>>,
    unused57: [Handle; 5],
    pub call_void_method_v: Option<CallV<()>>,
    pub call_void_method_a: Option<CallA<()>>,
    unused64: [Handle; 30],
    pub get_field_id: Option<Lookup>,
    pub get_object_field: Option<Call<Handle>>,
    unused96: [Handle; 17],
    pub get_static_method_id: Option<Lookup>,
    pub call_static_object_method: Option<Call<Handle>>,
    pub call_static_object_method_v: Option<CallV<Handle>>,
    pub call_static_object_method_a: Option<CallA<Handle>>,
    pub call_static_boolean_method: Option<Call<u8>>,
    pub call_static_boolean_method_v: Option<CallV<u8>>,
    pub call_static_boolean_method_a: Option<CallA<u8>>,
    unused120: [Handle; 15],
    pub call_static_float_method: Option<Call<f32>>,
    pub call_static_float_method_v: Option<CallV<f32>>,
    pub call_static_float_method_a: Option<CallA<f32>>,
    unused138: [Handle; 6],
    pub get_static_field_id: Option<Lookup>,
    pub get_static_object_field: Option<Call<Handle>>,
    unused146: [Handle; 17],
    pub new_string: Option<unsafe extern "system" fn(*mut Env, *const u16, i32) -> Handle>,
    pub get_string_length: Option<OnObject<i32>>,
    pub get_string_chars: Option<unsafe extern "system" fn(*mut Env, Handle, *mut u8) -> *const u16>,
    pub release_string_chars: Option<unsafe extern "system" fn(*mut Env, Handle, *const u16)>,
    pub new_string_utf: Option<unsafe extern "system" fn(*mut Env, *const c_char) -> Handle>,
    pub get_string_utf_length: Option<OnObject<i32>>,
    pub get_string_utf_chars: Option<unsafe extern "system" fn(*mut Env, Handle, *mut u8) -> *const c_char>,
    pub release_string_utf_chars: Option<unsafe extern "system" fn(*mut Env, Handle, *const c_char)>,
    pub get_array_length: Option<OnObject<i32>>,
    pub new_object_array: Option<unsafe extern "system" fn(*mut Env, i32, Handle, Handle) -> Handle>,
    pub get_object_array_element: Option<unsafe extern "system" fn(*mut Env, Handle, i32) -> Handle>,
    unused174: [Handle; 2],
    pub new_byte_array: Option<unsafe extern "system" fn(*mut Env, i32) -> Handle>,
    unused177: [Handle; 2],
    pub new_int_array: Option<unsafe extern "system" fn(*mut Env, i32) -> Handle>,
    unused180: [Handle; 4],
    pub get_byte_array_elements: Option<unsafe extern "system" fn(*mut Env, Handle, *mut u8) -> *mut i8>,
    unused185: [Handle; 7],
    pub release_byte_array_elements: Option<unsafe extern "system" fn(*mut Env, Handle, *mut i8, i32)>,
    unused193: [Handle; 7],
    pub get_byte_array_region: Option<GetRegion<i8>>,
    unused201: [Handle; 2],
    pub get_int_array_region: Option<GetRegion<i32>>,
    unused204: [Handle; 4],
    pub set_byte_array_region: Option<SetRegion<i8>>,
    unused209: [Handle; 2],
    pub set_int_array_region: Option<SetRegion<i32>>,
    unused212: [Handle; 3],
    pub register_natives: Option<unsafe extern "system" fn(*mut Env, Handle, *const NativeMethod, i32) -> i32>,
    pub unregister_natives: Option<OnObject<i32>>,
    unused217: [Handle; 2],
    pub get_java_vm: Option<unsafe extern "system" fn(*mut Env, *mut *mut Vm) -> i32>,
    unused220: [Handle; 8],
    pub exception_check: Option<unsafe extern "system" fn(*mut Env) -> u8>,
    unused229: [Handle; 1],
    pub get_direct_buffer_address: Option<OnObject<Handle>>,
    unused231: [Handle; 2],
}

impl Native {
    pub const SLOTS: usize = 233;
    /// A table without functions.
    pub const fn empty() -> Self {
        // SAFETY: All of it is null pointers, and functions that may be missing.
        unsafe { core::mem::zeroed() }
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
    assert!(size_of::<Native>() == Native::SLOTS * SLOT);
    assert!(offset_of!(Native, get_version) == 4 * SLOT);
    assert!(offset_of!(Native, find_class) == 6 * SLOT);
    assert!(offset_of!(Native, from_reflected_method) == 7 * SLOT);
    assert!(offset_of!(Native, from_reflected_field) == 8 * SLOT);
    assert!(offset_of!(Native, to_reflected_method) == 9 * SLOT);
    assert!(offset_of!(Native, get_superclass) == 10 * SLOT);
    assert!(offset_of!(Native, exception_occurred) == 15 * SLOT);
    assert!(offset_of!(Native, exception_clear) == 17 * SLOT);
    assert!(offset_of!(Native, fatal_error) == 18 * SLOT);
    assert!(offset_of!(Native, push_local_frame) == 19 * SLOT);
    assert!(offset_of!(Native, pop_local_frame) == 20 * SLOT);
    assert!(offset_of!(Native, new_global_ref) == 21 * SLOT);
    assert!(offset_of!(Native, delete_global_ref) == 22 * SLOT);
    assert!(offset_of!(Native, delete_local_ref) == 23 * SLOT);
    assert!(offset_of!(Native, is_same_object) == 24 * SLOT);
    assert!(offset_of!(Native, new_object_v) == 29 * SLOT);
    assert!(offset_of!(Native, new_object_a) == 30 * SLOT);
    assert!(offset_of!(Native, get_object_class) == 31 * SLOT);
    assert!(offset_of!(Native, is_instance_of) == 32 * SLOT);
    assert!(offset_of!(Native, get_method_id) == 33 * SLOT);
    assert!(offset_of!(Native, call_object_method) == 34 * SLOT);
    assert!(offset_of!(Native, call_object_method_v) == 35 * SLOT);
    assert!(offset_of!(Native, call_object_method_a) == 36 * SLOT);
    assert!(offset_of!(Native, call_boolean_method_a) == 39 * SLOT);
    assert!(offset_of!(Native, call_int_method_v) == 50 * SLOT);
    assert!(offset_of!(Native, call_int_method_a) == 51 * SLOT);
    assert!(offset_of!(Native, call_long_method_v) == 53 * SLOT);
    assert!(offset_of!(Native, call_long_method_a) == 54 * SLOT);
    assert!(offset_of!(Native, call_float_method_v) == 56 * SLOT);
    assert!(offset_of!(Native, call_void_method_v) == 62 * SLOT);
    assert!(offset_of!(Native, call_void_method_a) == 63 * SLOT);
    assert!(offset_of!(Native, get_field_id) == 94 * SLOT);
    assert!(offset_of!(Native, get_object_field) == 95 * SLOT);
    assert!(offset_of!(Native, get_static_method_id) == 113 * SLOT);
    assert!(offset_of!(Native, call_static_object_method) == 114 * SLOT);
    assert!(offset_of!(Native, call_static_object_method_v) == 115 * SLOT);
    assert!(offset_of!(Native, call_static_object_method_a) == 116 * SLOT);
    assert!(offset_of!(Native, call_static_boolean_method) == 117 * SLOT);
    assert!(offset_of!(Native, call_static_boolean_method_v) == 118 * SLOT);
    assert!(offset_of!(Native, call_static_boolean_method_a) == 119 * SLOT);
    assert!(offset_of!(Native, call_static_float_method) == 135 * SLOT);
    assert!(offset_of!(Native, call_static_float_method_v) == 136 * SLOT);
    assert!(offset_of!(Native, call_static_float_method_a) == 137 * SLOT);
    assert!(offset_of!(Native, get_static_field_id) == 144 * SLOT);
    assert!(offset_of!(Native, get_static_object_field) == 145 * SLOT);
    assert!(offset_of!(Native, new_string) == 163 * SLOT);
    assert!(offset_of!(Native, get_string_length) == 164 * SLOT);
    assert!(offset_of!(Native, get_string_chars) == 165 * SLOT);
    assert!(offset_of!(Native, release_string_chars) == 166 * SLOT);
    assert!(offset_of!(Native, new_string_utf) == 167 * SLOT);
    assert!(offset_of!(Native, get_string_utf_length) == 168 * SLOT);
    assert!(offset_of!(Native, get_string_utf_chars) == 169 * SLOT);
    assert!(offset_of!(Native, release_string_utf_chars) == 170 * SLOT);
    assert!(offset_of!(Native, get_array_length) == 171 * SLOT);
    assert!(offset_of!(Native, new_object_array) == 172 * SLOT);
    assert!(offset_of!(Native, get_object_array_element) == 173 * SLOT);
    assert!(offset_of!(Native, new_byte_array) == 176 * SLOT);
    assert!(offset_of!(Native, new_int_array) == 179 * SLOT);
    assert!(offset_of!(Native, get_byte_array_elements) == 184 * SLOT);
    assert!(offset_of!(Native, release_byte_array_elements) == 192 * SLOT);
    assert!(offset_of!(Native, get_byte_array_region) == 200 * SLOT);
    assert!(offset_of!(Native, get_int_array_region) == 203 * SLOT);
    assert!(offset_of!(Native, set_byte_array_region) == 208 * SLOT);
    assert!(offset_of!(Native, set_int_array_region) == 211 * SLOT);
    assert!(offset_of!(Native, register_natives) == 215 * SLOT);
    assert!(offset_of!(Native, unregister_natives) == 216 * SLOT);
    assert!(offset_of!(Native, get_java_vm) == 219 * SLOT);
    assert!(offset_of!(Native, exception_check) == 228 * SLOT);
    assert!(offset_of!(Native, get_direct_buffer_address) == 230 * SLOT);
    assert!(offset_of!(Invoke, attach_current_thread) == 4 * SLOT);
    assert!(offset_of!(Invoke, detach_current_thread) == 5 * SLOT);
    assert!(offset_of!(Invoke, get_env) == 6 * SLOT);
    assert!(offset_of!(Invoke, attach_current_thread_as_daemon) == 7 * SLOT);
};

/// The environment of this thread, if it has one.
///
/// # Safety
/// The machine must be null or a working one.
#[inline(always)]
pub unsafe fn env_for(vm: *mut Vm) -> Option<*mut Env> {
    let get = vm.as_ref()?.slots.as_ref()?.get_env?;
    let mut result = core::ptr::null_mut();
    (get(vm, &mut result, VERSION) == 0 && !result.is_null()).then_some(result.cast())
}

/// The functions of an environment.
///
/// # Safety
/// It must be null or a working one, and stay as it is while the result is used.
#[inline(always)]
pub unsafe fn table<'a>(env: *mut Env) -> Option<&'a Native> {
    env.as_ref()?.slots.as_ref()
}

pub fn valid_identifier(name: &[u8]) -> bool {
    !name.is_empty() && name.len() <= 64
        && (name[0].is_ascii_alphabetic() || matches!(name[0], b'_' | b'$'))
        && name.iter().all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$'))
}

pub fn valid_class(name: &[u8]) -> bool {
    !name.is_empty() && name.len() <= 240 && name.contains(&b'/')
        && name.split(|&c| c == b'/').all(valid_identifier)
}

pub mod general;
