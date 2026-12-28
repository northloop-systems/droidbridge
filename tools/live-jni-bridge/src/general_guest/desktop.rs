//! Desktop controls for Among Us. The Android build contains the PC keyboard
//! controls, but replaces that input mode with the on-screen joystick when it
//! loads settings on a phone. Select it once after loading; a later choice in
//! the game's own settings menu stands.
use super::{diag_text, inspect::export, Handle};
use core::{ffi::{c_char, CStr}, ptr};

/// ControlTypes.Keyboard. The values below it are the two touch joysticks.
const KEYBOARD: i32 = 2;

type Get = unsafe extern "C" fn(Handle) -> Handle;
type Member = unsafe extern "C" fn(Handle, *const c_char) -> Handle;
type Invoke = unsafe extern "C" fn(Handle, Handle, *const Handle, *mut Handle) -> Handle;
macro_rules! api { ($name:expr, $type:ty) => {{
    let f = export($name);
    if f.is_null() { return None; }
    core::mem::transmute::<Handle, $type>(f)
}}; }

/// Address of a named instance field.
unsafe fn field(object: Handle, name: &CStr) -> Option<*mut u8> {
    if object.is_null() { return None; }
    let field = api!(c"il2cpp_class_get_field_from_name", Member)(api!(c"il2cpp_object_get_class", Get)(object), name.as_ptr());
    if field.is_null() { return None; }
    Some(object.cast::<u8>().add(api!(c"il2cpp_field_get_offset", unsafe extern "C" fn(Handle) -> usize)(field)))
}
/// A class of the game's own code.
unsafe fn class(namespace: &CStr, name: &CStr) -> Option<Handle> {
    let mut count = 0usize;
    let assemblies = api!(c"il2cpp_domain_get_assemblies", unsafe extern "C" fn(Handle, *mut usize) -> *const Handle)(
        api!(c"il2cpp_domain_get", unsafe extern "C" fn() -> Handle)(), &mut count);
    (0..count).find_map(|i| {
        let image = api!(c"il2cpp_assembly_get_image", Get)(*assemblies.add(i));
        let file = api!(c"il2cpp_image_get_name", unsafe extern "C" fn(Handle) -> *const c_char)(image);
        if CStr::from_ptr(file) != c"Assembly-CSharp.dll" { return None; }
        let class = api!(c"il2cpp_class_from_name", unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> Handle)(
            image, namespace.as_ptr(), name.as_ptr());
        (!class.is_null()).then_some(class)
    })
}
/// Call a static method without arguments.
unsafe fn invoke(class: Handle, name: &CStr) -> Option<Handle> {
    let method = api!(c"il2cpp_class_get_method_from_name", unsafe extern "C" fn(Handle, *const c_char, i32) -> Handle)(class, name.as_ptr(), 0);
    if method.is_null() { return None; }
    let mut error = ptr::null_mut();
    let result = api!(c"il2cpp_runtime_invoke", Invoke)(method, ptr::null_mut(), ptr::null(), &mut error);
    (error.is_null() && !result.is_null()).then_some(result)
}
unsafe fn select() -> Option<()> {
    let class = class(c"AmongUs.Data", c"DataManager")?;
    let loaded = api!(c"il2cpp_object_unbox", Get)(invoke(class, c"get_IsSettingsLoaded")?);
    if *loaded.cast::<u8>() == 0 { return None; }
    let input = *field(invoke(class, c"get_Settings")?, c"input")?.cast::<Handle>();
    let mode = field(input, c"inputMode")?.cast::<i32>();
    if (0..KEYBOARD).contains(&*mode) { *mode = KEYBOARD; }
    diag_text(b"desktop controls selected\0".as_ptr().cast());
    Some(())
}
/// What the game takes for the last used input: 0 gamepad, 1 keyboard, 2 touch.
pub(super) unsafe fn input_type() -> Option<i32> {
    let field = api!(c"il2cpp_class_get_field_from_name", Member)(class(c"", c"ActiveInputManager")?, c"currentControlType".as_ptr());
    if field.is_null() { return None; }
    let mut value = 0i32;
    api!(c"il2cpp_field_static_get_value", unsafe extern "C" fn(Handle, *mut i32))(field, &mut value);
    Some(value)
}
/// Call from Unity's main thread, between frames.
pub(super) unsafe fn apply(call: usize) {
    static mut DONE: bool = false;
    if DONE || call % 30 != 0 || export(c"il2cpp_init").is_null() { return; }
    DONE = select().is_some();
}
