//! The part of Unity's scripting engine that the bridge's diagnostics read: one
//! class with one method and one field, inside another class.
use ddb_fixture_jni::Handle;
use std::{ffi::{c_char, CStr}, ptr::null_mut, sync::atomic::{AtomicI32, Ordering}};

fn at(object: &'static usize) -> Handle { std::ptr::from_ref(object).cast_mut().cast() }
static DOMAIN: usize = 1;
static IMAGE: usize = 2;
static CLASS: usize = 3;
static OUTER: usize = 4;
static FIELD: usize = 5;
/// Gives `object` first, and then nothing.
unsafe fn once(at: *mut Handle, object: Handle) -> Handle { if (*at).is_null() { *at = object; object } else { null_mut() } }

#[no_mangle]
extern "C" fn il2cpp_init() {}
#[no_mangle]
extern "C" fn il2cpp_domain_get() -> Handle { at(&DOMAIN) }
#[no_mangle]
unsafe extern "C" fn il2cpp_domain_get_assemblies(_: Handle, count: *mut usize) -> *const Handle { *count = 1; Box::leak(Box::new(at(&IMAGE))) }
#[no_mangle]
extern "C" fn il2cpp_assembly_get_image(assembly: Handle) -> Handle { assembly }
#[no_mangle]
extern "C" fn il2cpp_image_get_name(_: Handle) -> *const c_char { c"Game.dll".as_ptr() }
#[no_mangle]
extern "C" fn il2cpp_image_get_class_count(_: Handle) -> usize { 2 }
#[no_mangle]
extern "C" fn il2cpp_image_get_class(_: Handle, i: usize) -> Handle { at([&OUTER, &CLASS][i]) }
#[no_mangle]
extern "C" fn il2cpp_class_get_name(class: Handle) -> *const c_char { if class == at(&OUTER) { c"Outer" } else { c"Inner" }.as_ptr() }
#[no_mangle]
extern "C" fn il2cpp_class_get_declaring_type(class: Handle) -> Handle { if class == at(&OUTER) { null_mut() } else { at(&OUTER) } }
#[no_mangle]
unsafe extern "C" fn il2cpp_class_get_methods(_: Handle, at: *mut Handle) -> Handle {
    let code = Box::leak(Box::new([(il2cpp_init as extern "C" fn() as usize) + 16]));
    once(at, std::ptr::from_mut(code).cast())
}
#[no_mangle]
extern "C" fn il2cpp_method_get_name(_: Handle) -> *const c_char { c"Update".as_ptr() }
#[no_mangle]
unsafe extern "C" fn il2cpp_class_get_fields(_: Handle, to: *mut Handle) -> Handle { once(to, at(&FIELD)) }
#[no_mangle]
extern "C" fn il2cpp_field_get_name(_: Handle) -> *const c_char { c"speed".as_ptr() }
#[no_mangle]
extern "C" fn il2cpp_field_get_offset(_: Handle) -> usize { 0x18 }

extern "C" fn time() -> f32 { 60.0 }
extern "C" fn frames() -> i32 { 1800 }
extern "C" fn gamepads() -> *const [usize; 4] { static NONE: [usize; 4] = [0, 0, 0, 2]; &NONE }
#[no_mangle]
unsafe extern "C" fn il2cpp_resolve_icall(name: *const c_char) -> Handle {
    match CStr::from_ptr(name).to_str().unwrap() {
        "UnityEngine.Time::get_time()" => time as Handle,
        "UnityEngine.Time::get_frameCount()" => frames as Handle,
        "UnityEngine.Input::GetJoystickNames()" => gamepads as Handle,
        _ => null_mut(),
    }
}

/// Of the other library that the bridge starts.
#[no_mangle]
extern "C" fn EOS_Logging_SetLogLevel(category: i32, level: i32) -> i32 {
    static TIMES: AtomicI32 = AtomicI32::new(0);
    if TIMES.fetch_add(1, Ordering::Relaxed) == 0 { crate::see(format!("log level {category} {level}")); }
    0
}
