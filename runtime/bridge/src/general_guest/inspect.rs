//! Diagnostics for a session with a `verbose` file: compare the game clock with
//! real time through il2cpp's own exports. With a `dump` file, also list every
//! C# method and field once, for reading disassembly.
use super::Handle;
use core::{ffi::{c_char, CStr}, fmt::Write, ptr, sync::atomic::{AtomicBool, Ordering}};
use ddb_system::{exists, uptime, File, Library, Mutex, Writer, ERRORS};

/// Text of the game.
unsafe fn name<'a>(text: *const c_char) -> &'a str { CStr::from_ptr(text).to_str().unwrap_or("?") }
pub(super) unsafe fn export(name: &CStr) -> Handle {
    Library::open(c"/fixture/libil2cpp.so").and_then(|l| l.symbol(name)).map_or(ptr::null_mut(), ptr::NonNull::as_ptr)
}
unsafe fn icall(name: &CStr) -> Handle {
    let find = export(c"il2cpp_resolve_icall");
    if find.is_null() { return find; }
    core::mem::transmute::<Handle, unsafe extern "C" fn(*const c_char) -> Handle>(find)(name.as_ptr())
}
/// Call from Unity's main thread, between frames.
pub(super) unsafe fn trace() {
    dump();
    static LAST: Mutex<(i64, f64, i32)> = Mutex::new((0, 0.0, 0));
    let mut last = LAST.lock();
    let now = uptime();
    if now - last.0 < 5_000_000_000 { return; }
    let (time, frames) = (icall(c"UnityEngine.Time::get_time()"), icall(c"UnityEngine.Time::get_frameCount()"));
    if time.is_null() || frames.is_null() { return; }
    let time = f64::from(core::mem::transmute::<Handle, unsafe extern "C" fn() -> f32>(time)());
    let frames = core::mem::transmute::<Handle, unsafe extern "C" fn() -> i32>(frames)();
    let real = (now - last.0) as f64 / 1e9;
    if last.0 != 0 {
        let _ = writeln!(Writer::new(&ERRORS), "game clock: {:.2} game seconds in {real:.2} real seconds, {:.1} frames per second",
            time - last.1, f64::from(frames - last.2) / real);
    }
    *last = (now, time, frames);
    let names = icall(c"UnityEngine.Input::GetJoystickNames()");
    if names.is_null() { return; }
    let names = core::mem::transmute::<Handle, unsafe extern "C" fn() -> Handle>(names)();
    // An il2cpp array keeps its length after the object header and bounds.
    if !names.is_null() { let _ = writeln!(Writer::new(&ERRORS), "gamepads: {}", *names.cast::<usize>().add(3)); }
}

/// Write /tmp/il2cpp.txt: per class, methods with code addresses relative to
/// `il2cpp_init`, and fields with offsets.
unsafe fn dump() {
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.load(Ordering::Relaxed) || !exists(c"/ddb-live/dump") { return; }
    DONE.store(true, Ordering::Relaxed);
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
    let Some(file) = File::create(c"/tmp/il2cpp.txt") else { return; };
    let mut to = Writer::new(&file);
    for a in 0..count {
        let image = image(*assemblies.add(a));
        let _ = writeln!(to, "# {}", name(image_name(image)));
        for i in 0..classes(image) {
            let class = class(image, i);
            let outer = outer(class);
            let _ = if outer.is_null() { writeln!(to, "C {}", name(class_name(class))) } else { writeln!(to, "C {}/{}", name(class_name(outer)), name(class_name(class))) };
            let mut at = core::ptr::null_mut();
            loop {
                let method = methods(class, &mut at);
                if method.is_null() { break; }
                let code = *method.cast::<usize>();
                if code != 0 { let _ = writeln!(to, "M {} {}", code.wrapping_sub(base), name(method_name(method))); }
            }
            at = core::ptr::null_mut();
            loop {
                let field = fields(class, &mut at);
                if field.is_null() { break; }
                let _ = writeln!(to, "F {:x} {}", offset(field), name(field_name(field)));
            }
        }
    }
}
