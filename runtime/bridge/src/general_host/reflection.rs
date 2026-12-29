//! While a native method for reflection runs, the ARM64 side may look at the objects it
//! got. It knows them by the number of a place; no address goes over the wire.
use super::{g, jni::{Jni, Object}, wire, Returned};
use std::io::{BufRead, Write};

pub(super) fn serve<'j>(jni: Jni<'j>, given: [Option<Object<'j>>; 4], reader: &mut impl BufRead, writer: &mut impl Write) -> Option<Returned<'j>> {
    let mut places = [const { None }; g::REFLECTION_SLOTS];
    for (place, object) in places[1..].iter_mut().zip(given) { *place = object; }
    let mut next = 5;
    for _ in 0..g::REFLECTION_STEPS {
        let (does, a, b) = g::reflection_command(wire::line(reader)?.as_bytes())?;
        // The first place is for null. Any other must hold something to be used.
        if a != 0 && places[a].is_none() || does == b'S' && b != 0 && places[b].is_none() { return None; }
        let found = match does {
            b'Z' => return Some(Returned::Object(places[a].take())),
            b'D' => { places[a] = None; None }
            b'C' => Some(jni.class_of(places[a].as_ref()?)?),
            b'E' => jni.element(places[a].as_ref()?, i32::try_from(b).ok()?)?,
            _ => {
                let same = match (&places[a], &places[b]) { (Some(a), Some(b)) => jni.same(a, b)?, (None, None) => true, _ => false };
                wire::say(writer, &format!("V{}\n", u8::from(same)))?;
                continue;
            }
        };
        let place = if found.is_some() { *places.get_mut(next)? = found; next += 1; next - 1 } else { 0 };
        wire::say(writer, &format!("V{place:x}\n"))?;
    }
    None
}
