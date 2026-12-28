//! Restricted JNI for threads Unity attaches itself. Workers own frames, byte
//! arrays and interned strings. They have no Java classes or objects, so every
//! other operation reports "unavailable" instead of jumping through a null slot.
use super::{Native,arrays,trust, diag_class, equals, intern_ascii, literal, threads, Env, Handle, DIAG_LITERALS};
use core::{ffi::c_char, ptr, sync::atomic::{AtomicI32, Ordering}};

static DEPTHS: [AtomicI32; threads::MAX_ATTACH] = [const { AtomicI32::new(0) }; threads::MAX_ATTACH];

unsafe fn depth(env: *mut Env) -> Option<&'static AtomicI32> { DEPTHS.get(threads::worker_index(env)?) }

unsafe extern "system" fn unavailable() -> usize { 0 }
unsafe extern "system" fn push(env: *mut Env, _: i32) -> i32 {
    let Some(depth) = depth(env) else { return -1; };
    depth.fetch_add(1, Ordering::Relaxed);
    0
}
unsafe extern "system" fn pop(env: *mut Env, result: Handle) -> Handle {
    let Some(depth) = depth(env) else { return ptr::null_mut(); };
    let parent = (depth.load(Ordering::Relaxed) - 1).max(0);
    depth.store(parent, Ordering::Relaxed);
    arrays::expire_locals(parent, result);
    result
}
/// Drop everything a thread still holds when it detaches.
pub(super) unsafe fn detached(index: usize) {
    if let Some(depth) = DEPTHS.get(index) { depth.store(0, Ordering::Relaxed); }
    arrays::expire_locals(-1, ptr::null_mut());
}
unsafe extern "system" fn new_global(_: *mut Env, h: Handle) -> Handle {
    arrays::retain_global(h);
    if literal(h) || diag_class(h) || trust::object(h) || arrays::extra(h).is_some() { h } else { ptr::null_mut() }
}
unsafe extern "system" fn delete_global(_: *mut Env, h: Handle) { arrays::release_global(h); }
unsafe extern "system" fn delete_local(_: *mut Env, h: Handle) { arrays::release_local(h); }
unsafe extern "system" fn same(_: *mut Env, a: Handle, b: Handle) -> u8 { u8::from(a == b) }
unsafe extern "system" fn new_byte(env: *mut Env, length: i32) -> Handle {
    let Some(depth) = depth(env) else { return ptr::null_mut(); };
    arrays::temporary(length, depth.load(Ordering::Relaxed))
}
unsafe extern "system" fn length(_: *mut Env, h: Handle) -> i32 { trust::length(h).or_else(|| arrays::extra(h)).unwrap_or(0) }
unsafe extern "system" fn find_class(_: *mut Env, name: *const c_char) -> Handle { trust::class(name).unwrap_or(ptr::null_mut()) }
unsafe extern "system" fn method_id(_: *mut Env, _: Handle, name: *const c_char, sig: *const c_char) -> Handle {
    trust::method(name, sig).unwrap_or(ptr::null_mut())
}
unsafe extern "system" fn call(_: *mut Env, target: Handle, method: Handle, _: Handle) -> Handle {
    trust::call(target, method).unwrap_or(ptr::null_mut())
}
unsafe extern "system" fn element(_: *mut Env, h: Handle, index: i32) -> Handle {
    trust::element(h, index).unwrap_or(ptr::null_mut())
}
unsafe extern "system" fn instance(_: *mut Env, h: Handle, class: Handle) -> u8 {
    u8::from(h.is_null() || trust::instance(h, class) == Some(true))
}
unsafe extern "system" fn bytes(_: *mut Env, h: Handle, copy: *mut u8) -> *mut i8 {
    if arrays::extra(h).is_none() { return ptr::null_mut(); }
    if !copy.is_null() { copy.write(0); }
    h.cast()
}
/// Elements alias the array, so release has nothing to copy back. Short text is
/// logged because it names the Java lookup the worker is about to lose.
unsafe extern "system" fn release(_: *mut Env, h: Handle, _: *mut i8, _: i32) {
    let Some(size @ 1..=200) = arrays::extra(h) else { return; };
    if trust::encoded(h).is_some() { return; }
    arrays::diagnostic(b"Probe: worker string ");
    arrays::diagnostic(core::slice::from_raw_parts(h.cast(), size as usize));
    arrays::diagnostic(b"\n");
}
unsafe fn span(h: Handle, start: i32, count: i32) -> Option<*mut i8> {
    let size = arrays::extra(h)?;
    (start >= 0 && count >= 0 && start.checked_add(count)? <= size).then(|| h.cast::<i8>().add(start as usize))
}
unsafe extern "system" fn get_region(_: *mut Env, h: Handle, start: i32, count: i32, out: *mut i8) {
    if let Some(from) = span(h, start, count) { ptr::copy(from, out, count as usize); }
}
unsafe extern "system" fn set_region(_: *mut Env, h: Handle, start: i32, count: i32, input: *const i8) {
    // Interned strings double as read-only arrays and must stay immutable.
    if literal(h) || trust::encoded(h).is_some() { return; }
    if let Some(to) = span(h, start, count) { ptr::copy(input, to, count as usize); }
}
unsafe extern "system" fn new_string_utf(_: *mut Env, text: *const c_char) -> Handle {
    if text.is_null() { return ptr::null_mut(); }
    DIAG_LITERALS.iter().find(|v| equals(text, v)).map(|v| v.as_ptr() as Handle)
        .or_else(|| intern_ascii(text)).unwrap_or(ptr::null_mut())
}
unsafe extern "system" fn utf_chars(_: *mut Env, h: Handle, copy: *mut u8) -> *const c_char {
    if !literal(h) { return ptr::null(); }
    if !copy.is_null() { copy.write(0); }
    h.cast()
}
unsafe extern "system" fn utf_length(_: *mut Env, h: Handle) -> i32 {
    if literal(h) { arrays::extra(h).unwrap_or(0) } else { 0 }
}

pub(super) fn install(table: &mut Native) {
    table.slots7_20[19 - 7] = push as Handle;
    table.slots7_20[20 - 7] = pop as Handle;
    table.find_class = Some(find_class);
    table.get_method_id = Some(method_id);
    table.get_static_method_id = Some(method_id);
    table.is_instance_of = Some(instance);
    table.slots34_35 = [call as Handle; 2];
    table.slots114_118[..3].fill(call as Handle);
    table.get_object_array_element = Some(element);
    table.new_global_ref = Some(new_global);
    table.delete_global_ref = Some(delete_global);
    table.delete_local_ref = Some(delete_local);
    table.is_same_object = Some(same);
    table.new_string_utf = Some(new_string_utf);
    table.get_string_utf_length = Some(utf_length);
    table.get_string_utf_chars = Some(utf_chars);
    table.get_array_length = Some(length);
    table.new_byte_array = Some(new_byte);
    table.slots180_199[184 - 180] = bytes as Handle;
    table.slots180_199[192 - 180] = release as Handle;
    table.get_byte_array_region = Some(get_region);
    table.set_byte_array_region = Some(set_region);
    fill(table);
}
/// Answer every operation that has no implementation with "unavailable".
pub(super) fn fill(table: &mut Native) {
    // The table is pointer-sized slots throughout. The first four are reserved.
    const SLOTS: usize = core::mem::size_of::<Native>() / core::mem::size_of::<Handle>();
    let slots = ptr::from_mut(table).cast::<Handle>();
    for i in 4..SLOTS {
        unsafe { if (*slots.add(i)).is_null() { slots.add(i).write(unavailable as Handle); } }
    }
}
