//! Diagnostics for a session with a `verbose` file: compare the game clock with
//! real time through il2cpp's own exports. With a `dump` file, also list every
//! C# method and field once, for reading disassembly.
use super::{desktop, dlopen, dlsym, input, Handle};
use core::ffi::{c_char, CStr};

unsafe extern "C" {
    fn dprintf(file: i32, format: *const c_char, ...) -> i32;
    fn access(path: *const c_char, mode: i32) -> i32;
    fn creat(path: *const c_char, mode: u32) -> i32;
    fn close(file: i32) -> i32;
}
pub(super) unsafe fn export(name: &CStr) -> Handle {
    let module = dlopen(b"/fixture/libil2cpp.so\0".as_ptr(), 2);
    if module.is_null() { module } else { dlsym(module, name.as_ptr().cast()) }
}
unsafe fn icall(name: &CStr) -> Handle {
    let find = export(c"il2cpp_resolve_icall");
    if find.is_null() { return find; }
    core::mem::transmute::<Handle, unsafe extern "C" fn(*const c_char) -> Handle>(find)(name.as_ptr())
}
/// Call from Unity's main thread, between frames.
pub(super) unsafe fn trace() {
    dump();
    static mut TYPE: i32 = -1;
    if let Some(now) = desktop::input_type().filter(|t| *t != TYPE) {
        TYPE = now;
        dprintf(2, c"input type: %d\n".as_ptr(), now);
    }
    static mut LAST: (i64, f64, i32) = (0, 0.0, 0);
    let now = input::uptime();
    if now - LAST.0 < 5_000_000_000 { return; }
    let (time, frames) = (icall(c"UnityEngine.Time::get_time()"), icall(c"UnityEngine.Time::get_frameCount()"));
    if time.is_null() || frames.is_null() { return; }
    let time = f64::from(core::mem::transmute::<Handle, unsafe extern "C" fn() -> f32>(time)());
    let frames = core::mem::transmute::<Handle, unsafe extern "C" fn() -> i32>(frames)();
    let real = (now - LAST.0) as f64 / 1e9;
    if LAST.0 != 0 {
        dprintf(2, c"game clock: %.2f game seconds in %.2f real seconds, %.1f frames per second\n".as_ptr(),
            time - LAST.1, real, f64::from(frames - LAST.2) / real);
    }
    LAST = (now, time, frames);
    let names = icall(c"UnityEngine.Input::GetJoystickNames()");
    if names.is_null() { return; }
    let names = core::mem::transmute::<Handle, unsafe extern "C" fn() -> Handle>(names)();
    // An il2cpp array keeps its length after the object header and bounds.
    if !names.is_null() { dprintf(2, c"gamepads: %ld\n".as_ptr(), *names.cast::<usize>().add(3)); }
}

/// Write /tmp/il2cpp.txt: per class, methods with code addresses relative to
/// `il2cpp_init`, and fields with offsets.
unsafe fn dump() {
    static mut DONE: bool = false;
    if DONE || access(c"/ddb-live/dump".as_ptr(), 0) != 0 { return; }
    DONE = true;
    type Get = unsafe extern "C" fn(Handle) -> Handle;
    type Name = unsafe extern "C" fn(Handle) -> *const c_char;
    type Next = unsafe extern "C" fn(Handle, *mut Handle) -> Handle;
    type Count = unsafe extern "C" fn(Handle) -> usize;
    macro_rules! api { ($name:expr, $type:ty) => {{
        let f = export($name);
        if f.is_null() { return; }
        core::mem::transmute::<Handle, $type>(f)
    }}; }
    let base = export(c"il2cpp_init") as usize;
    let domain = api!(c"il2cpp_domain_get", unsafe extern "C" fn() -> Handle)();
    let mut count = 0usize;
    let assemblies = api!(c"il2cpp_domain_get_assemblies", unsafe extern "C" fn(Handle, *mut usize) -> *const Handle)(domain, &mut count);
    let (image, image_name) = (api!(c"il2cpp_assembly_get_image", Get), api!(c"il2cpp_image_get_name", Name));
    let (classes, class) = (api!(c"il2cpp_image_get_class_count", Count), api!(c"il2cpp_image_get_class", unsafe extern "C" fn(Handle, usize) -> Handle));
    let (class_name, outer) = (api!(c"il2cpp_class_get_name", Name), api!(c"il2cpp_class_get_declaring_type", Get));
    let (methods, method_name) = (api!(c"il2cpp_class_get_methods", Next), api!(c"il2cpp_method_get_name", Name));
    let (fields, field_name) = (api!(c"il2cpp_class_get_fields", Next), api!(c"il2cpp_field_get_name", Name));
    let offset = api!(c"il2cpp_field_get_offset", Count);
    let file = creat(c"/tmp/il2cpp.txt".as_ptr(), 0o600);
    if file < 0 { return; }
    for a in 0..count {
        let image = image(*assemblies.add(a));
        dprintf(file, c"# %s\n".as_ptr(), image_name(image));
        for i in 0..classes(image) {
            let class = class(image, i);
            let outer = outer(class);
            dprintf(file, c"C %s%s%s\n".as_ptr(), if outer.is_null() { c"".as_ptr() } else { class_name(outer) },
                if outer.is_null() { c"".as_ptr() } else { c"/".as_ptr() }, class_name(class));
            let mut at = core::ptr::null_mut();
            loop {
                let method = methods(class, &mut at);
                if method.is_null() { break; }
                let code = *method.cast::<usize>();
                if code != 0 { dprintf(file, c"M %ld %s\n".as_ptr(), code.wrapping_sub(base), method_name(method)); }
            }
            at = core::ptr::null_mut();
            loop {
                let field = fields(class, &mut at);
                if field.is_null() { break; }
                dprintf(file, c"F %lx %s\n".as_ptr(), offset(field), field_name(field));
            }
        }
    }
    close(file);
}
