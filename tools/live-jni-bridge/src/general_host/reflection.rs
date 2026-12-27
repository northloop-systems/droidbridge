//! Only the native frame's object references may be used. HotSpot owns all
//! local references until this frame returns. No guest address enters JNI.
use super::{abi, g, no_exception, read_line, request, Env, Handle, LocalRef, Outcome};
use std::{io::{BufRead, Write}, ptr};

pub(super) unsafe fn serve(
    env: *mut Env, receiver: Handle, inputs: [Handle; 3], length: i64,
    reader: &mut impl BufRead, writer: &mut impl Write,
) -> Option<Outcome> {
    let table = abi::table(env)?;
    let mut slots = [ptr::null_mut(); g::REFLECTION_SLOTS];
    slots[1] = receiver;
    slots[2..5].copy_from_slice(&inputs);
    let mut next = 5;
    for _ in 0..g::REFLECTION_STEPS {
        let line = read_line(reader).ok()?;
        let (op, a, b) = g::reflection_command(line.as_bytes())?;
        let target = slots[a];
        if a != 0 && target.is_null() { return None; }
        let value = match op {
            b'Z' => return Some(Outcome::Reference(target)),
            b'D' => { slots[a] = ptr::null_mut(); 0 }
            b'S' => {
                if b != 0 && slots[b].is_null() { return None; }
                usize::from(table.is_same_object?(env, target, slots[b]) != 0)
            }
            _ => {
                let result = match op {
                    b'C' => table.get_object_class?(env, target),
                    b'E' if (b as i64) < length => table.get_object_array_element?(env, target, b as i32),
                    b'M' => {
                        // Only query the actual Method parameter, never an
                        // arbitrary app object or a guest-provided method ID.
                        let (name, descriptor) = g::METHOD_GETTERS[b];
                        let class = table.get_object_class?(env, target);
                        if class.is_null() || !no_exception(table, env) { return None; }
                        let class = LocalRef { table, env, reference: class };
                        let id = table.get_method_id?(env, class.reference, name.as_ptr().cast(), descriptor.as_ptr().cast());
                        if id.is_null() || !no_exception(table, env) { return None; }
                        table.call_object_method_a?(env, target, id, ptr::null())
                    }
                    _ => return None,
                };
                if !no_exception(table, env) { return None; }
                if result.is_null() {
                    if op != b'E' { return None; }
                    0
                } else {
                    *slots.get_mut(next)? = result;
                    next += 1;
                    next - 1
                }
            }
        };
        if !no_exception(table, env) { return None; }
        request(writer, &format!("V{value:x}")).ok()?;
    }
    None
}
