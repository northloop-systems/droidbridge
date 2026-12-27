//! A bounded snapshot of actual JVM object identities, not object contents.
use super::{abi, Env, Handle, LocalRef, g, no_exception, Session};

pub(super) unsafe fn input(env: *mut Env, receiver: Handle, session: &Session, method: &g::Method, array: Handle) -> Option<Vec<u8>> {
    let table = abi::table(env)?;
    let same = table.is_same_object?;
    let actual = table.get_object_class?(env, array);
    if actual.is_null() { return None; }
    let actual = LocalRef { table, env, reference: actual };
    let mut descriptor = [0; g::MAX_DESCRIPTOR];
    let descriptor = method.descriptor(&session.plan, &mut descriptor)?;
    // FindClass is in the actual declaring app native frame. JNI class mirrors
    // must agree, not just their names.
    let mut name = descriptor.get(1..descriptor.len()-3)?.to_vec();
    name.push(0);
    let array_class = table.find_class?(env, name.as_ptr().cast());
    if array_class.is_null() { return None; }
    let array_class = LocalRef { table, env, reference: array_class };
    if !no_exception(table, env) || same(env, actual.reference, array_class.reference) == 0 { return None; }
    let length = usize::try_from(table.get_array_length?(env, array)).ok()?;
    if length > g::MAX_OBJECT_ARRAY || !no_exception(table, env) { return None; }
    let component = session.classes[method.reference_class];
    let mut handles: Vec<Option<LocalRef>> = Vec::with_capacity(length);
    let mut ids = Vec::with_capacity(length);
    for i in 0..length {
        let value = table.get_object_array_element?(env, array, i as i32);
        if !no_exception(table, env) { return None; }
        if value.is_null() { handles.push(None); ids.push(0); continue; }
        let value = LocalRef { table, env, reference: value };
        let actual = table.get_object_class?(env, value.reference);
        if actual.is_null() { return None; }
        let actual = LocalRef { table, env, reference: actual };
        if !no_exception(table, env) || same(env, actual.reference, component) == 0 { return None; }
        let id = if !method.is_static && same(env, value.reference, receiver) != 0 { 1 }
            else if let Some(prior) = handles.iter().position(|entry| entry.as_ref().is_some_and(|entry| same(env, entry.reference, value.reference) != 0)) { ids[prior] }
            else { (i+2) as u8 };
        ids.push(id);
        handles.push(Some(value));
    }
    no_exception(table, env).then_some(ids)
}
