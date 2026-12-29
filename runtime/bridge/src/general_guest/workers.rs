//! Restricted JNI for threads Unity attaches itself. Workers own frames, byte
//! arrays and interned strings. They have no Java classes or objects, so every
//! other operation reports "unavailable" instead of jumping through a null slot.
use super::{arrays, classes, log::note_bytes, pool, threads, trust, Env, Handle, Native};
use core::{ffi::{c_char, c_void}, ptr::{self, null_mut}, slice::from_raw_parts, sync::atomic::{AtomicI32, Ordering}};

static DEPTHS: [AtomicI32; threads::MAX_ATTACH] = [const { AtomicI32::new(0) }; threads::MAX_ATTACH];

unsafe fn depth(env: *mut Env) -> Option<&'static AtomicI32> { DEPTHS.get(threads::worker_index(env)?) }

unsafe extern "system" fn unavailable() -> usize { 0 }
unsafe extern "system" fn push(env: *mut Env, _: i32) -> i32 {
    let Some(depth) = depth(env) else { return -1; };
    depth.fetch_add(1, Ordering::Relaxed);
    0
}
unsafe extern "system" fn pop(env: *mut Env, result: Handle) -> Handle {
    let Some(depth) = depth(env) else { return null_mut(); };
    let parent = (depth.load(Ordering::Relaxed) - 1).max(0);
    depth.store(parent, Ordering::Relaxed);
    arrays::expire_locals(parent, result);
    result
}
/// Drop everything a thread still holds when it detaches.
pub(super) unsafe fn detached(index: usize) {
    if let Some(depth) = DEPTHS.get(index) { depth.store(0, Ordering::Relaxed); }
    arrays::expire_locals(-1, null_mut());
}
unsafe extern "system" fn new_global(_: *mut Env, h: Handle) -> Handle {
    arrays::retain_global(h);
    if classes::name(h).is_some() || trust::object(h) || arrays::extra(h).is_some() { h } else { null_mut() }
}
unsafe extern "system" fn delete_global(_: *mut Env, h: Handle) { arrays::release_global(h); }
unsafe extern "system" fn delete_local(_: *mut Env, h: Handle) { arrays::release_local(h); }
unsafe extern "system" fn same(_: *mut Env, a: Handle, b: Handle) -> u8 { u8::from(a == b) }
unsafe extern "system" fn new_byte(env: *mut Env, length: i32) -> Handle {
    let Some(depth) = depth(env) else { return null_mut(); };
    arrays::temporary(length, depth.load(Ordering::Relaxed))
}
unsafe extern "system" fn length(_: *mut Env, h: Handle) -> i32 { trust::length(h).or_else(|| arrays::extra(h)).unwrap_or(0) }
/// A class would promise the app more than there is for these threads.
unsafe extern "system" fn find_class(_: *mut Env, name: *const c_char) -> Handle { trust::class(name).unwrap_or(null_mut()) }
unsafe extern "system" fn method_id(_: *mut Env, _: Handle, name: *const c_char, signature: *const c_char) -> Handle {
    trust::method_id(name, signature).unwrap_or(null_mut())
}
unsafe extern "system" fn call(_: *mut Env, target: Handle, method: Handle) -> Handle { trust::call(target, method).unwrap_or(null_mut()) }
unsafe extern "system" fn call_v(env: *mut Env, target: Handle, method: Handle, _: Handle) -> Handle { call(env, target, method) }
unsafe extern "system" fn call_a(env: *mut Env, target: Handle, method: Handle, _: *const c_void) -> Handle { call(env, target, method) }
unsafe extern "system" fn element(_: *mut Env, h: Handle, index: i32) -> Handle {
    trust::element(h, index).unwrap_or(null_mut())
}
unsafe extern "system" fn instance(_: *mut Env, h: Handle, class: Handle) -> u8 {
    u8::from(h.is_null() || classes::name(class).is_some_and(|class| trust::is_instance(h, class) == Some(true)))
}
unsafe extern "system" fn bytes(_: *mut Env, h: Handle, copy: *mut u8) -> *mut i8 {
    if arrays::extra(h).is_none() { return null_mut(); }
    if !copy.is_null() { copy.write(0); }
    h.cast()
}
/// Elements alias the array, so release has nothing to copy back. Short text is
/// logged because it names the Java lookup the worker is about to lose.
unsafe extern "system" fn release(_: *mut Env, h: Handle, _: *mut i8, _: i32) {
    let Some(size @ 1..=200) = arrays::extra(h) else { return; };
    if trust::encoded(h).is_some() { return; }
    note_bytes(from_raw_parts(h.cast(), size as usize));
}
unsafe extern "system" fn get_region(_: *mut Env, h: Handle, start: i32, count: i32, out: *mut i8) {
    if let Some(from) = arrays::part(h, start, count) { ptr::copy(from, out, count as usize); }
}
unsafe extern "system" fn set_region(_: *mut Env, h: Handle, start: i32, count: i32, input: *const i8) {
    if !arrays::writable(h) { return; }
    if let Some(to) = arrays::part(h, start, count) { ptr::copy(input, to, count as usize); }
}
unsafe extern "system" fn new_string_utf(_: *mut Env, text: *const c_char) -> Handle { pool::intern(text).unwrap_or(null_mut()) }
unsafe extern "system" fn utf_chars(_: *mut Env, h: Handle, copy: *mut u8) -> *const c_char {
    if !pool::contains(h) { return ptr::null(); }
    if !copy.is_null() { copy.write(0); }
    h.cast()
}
unsafe extern "system" fn utf_length(_: *mut Env, h: Handle) -> i32 {
    if pool::contains(h) { arrays::extra(h).unwrap_or(0) } else { 0 }
}
unsafe extern "system" fn no_exception(_: *mut Env) -> u8 { 0 }

pub(super) fn install(table: &mut Native) {
    table.get_version = Some(threads::worker_version);
    table.get_java_vm = Some(threads::worker_vm);
    table.exception_check = Some(no_exception);
    table.push_local_frame = Some(push);
    table.pop_local_frame = Some(pop);
    table.find_class = Some(find_class);
    table.get_method_id = Some(method_id);
    table.get_static_method_id = Some(method_id);
    table.is_instance_of = Some(instance);
    table.call_object_method = Some(call);
    table.call_object_method_v = Some(call_v);
    table.call_static_object_method = Some(call);
    table.call_static_object_method_v = Some(call_v);
    table.call_static_object_method_a = Some(call_a);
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
    table.get_byte_array_elements = Some(bytes);
    table.release_byte_array_elements = Some(release);
    table.get_byte_array_region = Some(get_region);
    table.set_byte_array_region = Some(set_region);
    fill(table);
}
/// Answer every operation that has no implementation with "unavailable".
pub(super) fn fill(table: &mut Native) {
    let slots = ptr::from_mut(table).cast::<Handle>();
    // The first four are reserved.
    for i in 4..Native::SLOTS {
        // SAFETY: The table is that many pointers. The callers ignore what they do not expect.
        unsafe { if (*slots.add(i)).is_null() { slots.add(i).write(unavailable as Handle); } }
    }
}
