//! JNI for the app's main thread: classes, objects, references and calls of Java
//! methods. Each call goes to the file here that knows the method.
use super::{abi, app, args::Args, arrays, audio, classes, clipboard, device, eos, input, java, log::{note, note_text}, natives, owner_state, packs, play, pool, references::{Identity, Ref},
    reflection, refresh, softinput, strings, threads, trust, workers, anything, g, Env, Handle, Native, super::{bytes, complain}};
use core::{ffi::{c_char, c_void}, ptr::null_mut};

unsafe extern "system" fn version(env: *mut Env) -> i32 { if threads::owner_env(env) { abi::VERSION } else { -1 } }

unsafe extern "system" fn find_class(env: *mut Env, name: *const c_char) -> Handle {
    let Some(state) = owner_state(env) else { return null_mut(); };
    if state.ready {
        note_text(name);
        return classes::find_text(name).unwrap_or_else(|| { note("this class is unavailable"); null_mut() });
    }
    // JNI_OnLoad only gets the classes for which it has methods.
    let Some(owner) = (0..state.plan.class_count).find(|&i| !state.startup_live[i] && state.plan.classes[i].bytes() == bytes(name)) else {
        state.refuse("FindClass: unknown class");
        return null_mut();
    };
    state.startup_live[owner] = true;
    state.startup_class(owner)
}
unsafe extern "system" fn superclass(_: *mut Env, class: Handle) -> Handle { classes::parent(class).unwrap_or(null_mut()) }
unsafe extern "system" fn class_of(env: *mut Env, object: Handle) -> Handle {
    let Some(state) = owner_state(env) else { return null_mut(); };
    if let Some(name) = app::class(object).or_else(|| input::class(object)) { return classes::find(name).unwrap_or(null_mut()); }
    if let Some(class) = play::class(object) { return class; }
    if classes::name(object).is_some() || matches!(state.identity(object), Some(Identity::Class(_))) { return classes::find(c"java/lang/Class").unwrap_or(null_mut()); }
    if reflection::active(state) { return reflection::class(state, object); }
    if state.active_method.is_none() { state.refuse("GetObjectClass outside a call"); return null_mut(); }
    if let Some(class) = state.open_class(object) { return class; }
    // Unity keeps its player from an earlier call.
    if state.references.earlier(Ref::Receiver, object) { return classes::find(c"com/unity3d/player/UnityPlayer").unwrap_or(null_mut()); }
    note("the class of this object is unavailable");
    null_mut()
}
unsafe extern "system" fn is_instance(env: *mut Env, object: Handle, class: Handle) -> u8 {
    if object.is_null() { return 1; }
    let (Some(state), Some(name)) = (owner_state(env), classes::name(class)) else { return 0; };
    if let Some(own) = input::class(object) { return u8::from(name == own || name == c"android/view/InputEvent"); }
    if let Some(is) = trust::is_instance(object, name) { return u8::from(is); }
    if play::object(object) { return u8::from(play::class(object) == Some(class) || name == c"java/lang/Object"); }
    note_text(class.cast());
    // The only other objects are the arguments of a call, such as the activity.
    u8::from(state.packet.kind == g::REF_ASSET && state.references.find(object) == Some(Ref::Argument)
        && (name == c"android/app/Activity" || name == c"android/content/Context"))
}
unsafe extern "system" fn is_same(env: *mut Env, a: Handle, b: Handle) -> u8 {
    let Some(state) = owner_state(env) else { return 0; };
    if reflection::active(state) { return reflection::same(state, a, b); }
    match (state.identity(a), state.identity(b)) {
        (Some(a), Some(b)) => u8::from(a == b),
        _ if refresh::started() => u8::from(a == b),
        _ => { state.refuse("IsSameObject of an unknown reference"); 0 }
    }
}

/// Objects that exist only in this process and never expire.
fn known(h: Handle) -> bool {
    h == anything() || classes::name(h).is_some() || pool::contains(h) || app::object(h) || eos::object(h)
        || input::object(h) || trust::object(h) || play::object(h) || refresh::object(h)
}
/// Whether a reference may outlive its call. The app may also keep a receiver or
/// an argument, and it only ever gives them back.
unsafe fn lasts(env: *mut Env, h: Handle) -> bool {
    if h.is_null() { return false; }
    if known(h) { return true; }
    let Some(state) = owner_state(env) else { return false; };
    if state.references.earlier(Ref::Receiver, h) || state.references.earlier(Ref::Argument, h) || state.identity(h).is_some() { return true; }
    state.refuse("a global reference to an unknown object");
    false
}
unsafe extern "system" fn new_global(env: *mut Env, h: Handle) -> Handle {
    if arrays::extra(h).is_some() { arrays::retain_global(h); return h; }
    if lasts(env, h) { h } else { null_mut() }
}
unsafe extern "system" fn delete_global(env: *mut Env, h: Handle) {
    if arrays::extra(h).is_some() { return arrays::release_global(h); }
    lasts(env, h);
}
unsafe extern "system" fn delete_local(env: *mut Env, h: Handle) {
    if arrays::extra(h).is_some() { return arrays::release_local(h); }
    if known(h) { return; }
    if let Some(state) = owner_state(env) { state.close(h); }
}

/// The ID of a method or a field.
unsafe extern "system" fn member(_: *mut Env, class: Handle, name: *const c_char, signature: *const c_char) -> Handle {
    input::method_id(class, name, signature)
        .or_else(|| trust::method_id(name, signature))
        .or_else(|| softinput::method_id(name, signature))
        .or_else(|| clipboard::method_id(name, signature))
        .or_else(|| audio::method_id(class, name, signature))
        .or_else(|| play::method_id(class, name))
        .or_else(|| app::method_id(name, signature))
        .or_else(|| device::method_id(name, signature))
        .or_else(|| eos::method_id(class, name, signature))
        .or_else(|| java::method_id(name, signature))
        .or_else(|| packs::method_id(name, signature))
        .or_else(|| refresh::method_id(name, signature))
        .unwrap_or_else(|| { note_text(name); note_text(signature); null_mut() })
}
/// A reflected method is the same as its ID.
unsafe extern "system" fn from_reflected(_: *mut Env, method: Handle) -> Handle { method }
unsafe extern "system" fn to_reflected(_: *mut Env, _: Handle, method: Handle, _: u8) -> Handle { method }

unsafe fn call(object: Handle, method: Handle, args: Args) -> Handle {
    trust::call(object, method)
        .or_else(|| play::call(object, method, args))
        .or_else(|| eos::call(method, args))
        .or_else(|| java::call(object, method, args))
        .or_else(|| input::call(method, args))
        .or_else(|| clipboard::call(method))
        .or_else(|| app::call(method, args))
        .or_else(|| device::call(method, args))
        .or_else(|| refresh::call(method, args))
        .unwrap_or_else(|| { note("a method that returns an object is unavailable"); null_mut() })
}
unsafe extern "system" fn call_object(_: *mut Env, object: Handle, method: Handle) -> Handle { call(object, method, Args::NONE) }
unsafe extern "system" fn call_object_v(_: *mut Env, object: Handle, method: Handle, args: Handle) -> Handle { call(object, method, Args::List(args)) }
unsafe extern "system" fn call_object_a(_: *mut Env, object: Handle, method: Handle, args: *const c_void) -> Handle { call(object, method, Args::Values(args)) }
unsafe extern "system" fn new_object_a(_: *mut Env, class: Handle, method: Handle, _: *const c_void) -> Handle { play::create(class, method).unwrap_or(null_mut()) }
unsafe extern "system" fn call_int_v(_: *mut Env, object: Handle, method: Handle, args: Handle) -> i32 { input::call_int(object, method, Args::List(args)) }
unsafe extern "system" fn call_int_a(_: *mut Env, object: Handle, method: Handle, _: *const c_void) -> i32 { play::call_int(object, method).unwrap_or(0) }
unsafe extern "system" fn call_boolean_a(_: *mut Env, object: Handle, method: Handle, _: *const c_void) -> u8 { u8::from(play::call_int(object, method).unwrap_or(0) != 0) }
unsafe extern "system" fn call_long_v(_: *mut Env, object: Handle, method: Handle, _: Handle) -> i64 { refresh::call_long(method).unwrap_or_else(|| input::call_long(object, method)) }
unsafe extern "system" fn call_float_v(_: *mut Env, object: Handle, method: Handle, args: Handle) -> f32 { input::call_float(object, method, Args::List(args)) }
unsafe extern "system" fn call_void_v(env: *mut Env, _: Handle, method: Handle, args: Handle) {
    let args = Args::List(args);
    let _known = packs::call(method, args) || refresh::call_void(env, method) || softinput::call(method, args) || clipboard::call_void(method, args) || audio::call(method);
}
unsafe extern "system" fn call_void_a(_: *mut Env, object: Handle, method: Handle, args: *const c_void) { play::call_void(object, method, Args::Values(args)); }
unsafe extern "system" fn static_boolean(_: *mut Env, _: Handle, method: Handle) -> u8 { u8::from(eos::yes(method, Args::NONE)) }
unsafe extern "system" fn static_boolean_v(_: *mut Env, _: Handle, method: Handle, args: Handle) -> u8 { u8::from(eos::yes(method, Args::List(args))) }
/// The only ones are about the scale of the display.
unsafe extern "system" fn static_float(_: *mut Env, _: Handle, _: Handle) -> f32 { 1.0 }
unsafe extern "system" fn static_float_v(_: *mut Env, _: Handle, _: Handle, _: Handle) -> f32 { 1.0 }
unsafe extern "system" fn static_float_a(_: *mut Env, _: Handle, _: Handle, _: *const c_void) -> f32 { 1.0 }
unsafe extern "system" fn field(_: *mut Env, object: Handle, field: Handle) -> Handle { app::field(object, field).unwrap_or(null_mut()) }
unsafe extern "system" fn static_field(_: *mut Env, _: Handle, field: Handle) -> Handle {
    if eos::object(field) { return field; }
    play::field(field).or_else(|| app::static_field(field)).or_else(|| device::static_field(field)).unwrap_or(null_mut())
}

unsafe extern "system" fn new_array(_: *mut Env, length: i32, class: Handle, _: Handle) -> Handle {
    refresh::new_array(length, class).unwrap_or_else(|| { note("an array of objects is unavailable"); null_mut() })
}
unsafe extern "system" fn array_length(env: *mut Env, array: Handle) -> i32 {
    app::length(array).or_else(|| trust::length(array)).or_else(|| play::length(array)).unwrap_or_else(|| arrays::length(env, array))
}
unsafe extern "system" fn element(env: *mut Env, array: Handle, index: i32) -> Handle {
    app::element(array, index).or_else(|| trust::element(array, index)).or_else(|| play::element(array, index)).or_else(|| refresh::element(array, index))
        .or_else(|| reflection::element(owner_state(env)?, array, index)).unwrap_or(null_mut())
}

/// JNI has no exceptions here. If something failed, the session ends.
unsafe extern "system" fn exception(env: *mut Env) -> Handle {
    if check_exception(env) != 0 { fatal(env, c"pending bridge failure".as_ptr()); }
    null_mut()
}
unsafe extern "system" fn clear_exception(env: *mut Env) { exception(env); }
unsafe extern "system" fn check_exception(env: *mut Env) -> u8 { owner_state(env).map_or(1, |state| u8::from(state.failed)) }
unsafe extern "system" fn fatal(_: *mut Env, message: *const c_char) -> ! {
    complain("The app ends with a fatal error of JNI:");
    note_text(message);
    ddb_system::exit(87)
}

pub(super) fn install(table: &mut Native) {
    table.get_version = Some(version);
    table.find_class = Some(find_class);
    table.from_reflected_method = Some(from_reflected);
    table.from_reflected_field = Some(from_reflected);
    table.to_reflected_method = Some(to_reflected);
    table.get_superclass = Some(superclass);
    table.exception_occurred = Some(exception);
    table.exception_clear = Some(clear_exception);
    table.exception_check = Some(check_exception);
    table.fatal_error = Some(fatal);
    table.push_local_frame = Some(arrays::push_frame);
    table.pop_local_frame = Some(arrays::pop_frame);
    table.new_global_ref = Some(new_global);
    table.delete_global_ref = Some(delete_global);
    table.delete_local_ref = Some(delete_local);
    table.is_same_object = Some(is_same);
    table.get_object_class = Some(class_of);
    table.is_instance_of = Some(is_instance);
    table.get_method_id = Some(member);
    table.get_field_id = Some(member);
    table.get_static_method_id = Some(member);
    table.get_static_field_id = Some(member);
    table.new_object_v = Some(call_object_v);
    table.new_object_a = Some(new_object_a);
    table.call_object_method = Some(call_object);
    table.call_object_method_v = Some(call_object_v);
    table.call_object_method_a = Some(call_object_a);
    table.call_boolean_method_a = Some(call_boolean_a);
    table.call_int_method_v = Some(call_int_v);
    table.call_int_method_a = Some(call_int_a);
    table.call_long_method_v = Some(call_long_v);
    table.call_float_method_v = Some(call_float_v);
    table.call_void_method_v = Some(call_void_v);
    table.call_void_method_a = Some(call_void_a);
    table.call_static_object_method = Some(call_object);
    table.call_static_object_method_v = Some(call_object_v);
    table.call_static_object_method_a = Some(call_object_a);
    table.call_static_boolean_method = Some(static_boolean);
    table.call_static_boolean_method_v = Some(static_boolean_v);
    table.call_static_float_method = Some(static_float);
    table.call_static_float_method_v = Some(static_float_v);
    table.call_static_float_method_a = Some(static_float_a);
    table.get_object_field = Some(field);
    table.get_static_object_field = Some(static_field);
    table.new_string = Some(strings::new_string);
    table.get_string_length = Some(strings::length);
    table.get_string_chars = Some(strings::chars);
    table.release_string_chars = Some(strings::release_chars);
    table.new_string_utf = Some(strings::new_string_utf);
    table.get_string_utf_length = Some(strings::utf_length);
    table.get_string_utf_chars = Some(strings::utf_chars);
    table.release_string_utf_chars = Some(strings::release_utf_chars);
    table.get_array_length = Some(array_length);
    table.new_object_array = Some(new_array);
    table.get_object_array_element = Some(element);
    table.new_byte_array = Some(arrays::new_byte);
    table.new_int_array = Some(arrays::new_int);
    table.get_byte_array_elements = Some(arrays::elements);
    table.release_byte_array_elements = Some(arrays::release_elements);
    table.get_byte_array_region = Some(arrays::get_byte_region);
    table.get_int_array_region = Some(arrays::get_int_region);
    table.set_byte_array_region = Some(arrays::set_byte_region);
    table.set_int_array_region = Some(arrays::set_int_region);
    table.register_natives = Some(natives::register);
    table.unregister_natives = Some(natives::unregister);
    table.get_java_vm = Some(threads::owner_vm);
    workers::fill(table);
}
