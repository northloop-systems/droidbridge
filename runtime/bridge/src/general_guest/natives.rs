//! The app's own functions, which it registers for Java's native methods.
use super::{super::{abi::NativeMethod, bytes, complain, equals}, audio, classes, g, input, log::{note, note_text}, owner_state, packs, play, refresh, softinput, Env, Handle, State};
use core::{ffi::{c_char, CStr}, slice::from_raw_parts};

const MOST: i32 = 128;
/// One that the app registered after its start.
pub(super) struct Registered { pub class: Handle, pub name: *const c_char, pub signature: *const c_char, pub function: Handle }
impl Registered {
    pub unsafe fn is(&self, class: &CStr, name: &CStr, signature: &CStr) -> bool {
        classes::is(self.class, class) && equals(self.name, name) && equals(self.signature, signature)
    }
}

/// Whether this is the native for a method of the plan.
unsafe fn matches(state: &State, id: usize, native: &NativeMethod) -> bool {
    let method = &state.plan.methods[id];
    let mut descriptor = [0; g::MAX_DESCRIPTOR];
    bytes(native.name) == method.bytes()
        && method.descriptor(&state.plan, &mut descriptor).and_then(|d| CStr::from_bytes_with_nul(d).ok()).is_some_and(|d| equals(native.signature, d))
}
/// Methods with these signatures may be registered later: Unity does that for
/// the ones of its player.
fn may_come_later(signature: usize) -> bool { matches!(signature, 0 | 3 | 4 | 12 | 35 | 37) }
/// Whether JNI_OnLoad registered all that it had to.
pub(super) fn complete(state: &State) -> bool {
    let missing = (0..state.plan.method_count).filter(|&i| state.native[i].is_null() && !may_come_later(state.plan.methods[i].signature)).count();
    if missing > 0 { complain("The app does not have all of its native methods"); }
    missing == 0
}

/// During JNI_OnLoad: all of them must be in the plan, and none twice.
unsafe fn first(state: &mut State, class: Handle, natives: &[NativeMethod]) -> Option<()> {
    let owner = state.class_owner(class)?;
    for native in natives {
        let id = (0..state.plan.method_count).find(|&id| state.plan.methods[id].owner == owner && matches(state, id, native))?;
        if native.function.is_null() || !state.native[id].is_null() { return None; }
        state.native[id] = native.function;
    }
    Some(())
}
/// Later: take what the bridge needs.
unsafe fn later(state: &mut State, class: Handle, natives: &[NativeMethod]) -> Option<()> {
    let class_name = classes::name(class)?;
    for native in natives.iter().filter(|n| !n.function.is_null()) {
        let one = Registered { class, name: native.name, signature: native.signature, function: native.function };
        refresh::capture(&one);
        input::capture(&one);
        audio::capture(&one);
        softinput::capture(&one);
        packs::capture(&one);
        play::capture(&one);
        note_text(one.name);
        note_text(one.signature);
        for id in 0..state.plan.method_count {
            let method = &state.plan.methods[id];
            if may_come_later(method.signature) && state.native[id].is_null() && state.plan.classes[method.owner].bytes() == class_name.to_bytes() && matches(state, id, native) {
                state.native[id] = native.function;
            }
        }
    }
    Some(())
}
pub(super) unsafe extern "system" fn register(env: *mut Env, class: Handle, natives: *const NativeMethod, count: i32) -> i32 {
    let Some(state) = owner_state(env) else { return -1; };
    let done = (!state.failed && !natives.is_null() && (1..=MOST).contains(&count)).then(|| from_raw_parts(natives, count as usize))
        .and_then(|natives| if state.ready { later(state, class, natives) } else { first(state, class, natives) });
    if done.is_none() { state.refuse("RegisterNatives: unknown class or method"); return -1; }
    0
}
pub(super) unsafe extern "system" fn unregister(_: *mut Env, class: Handle) -> i32 {
    // FMOD does this when it ends.
    if !classes::is(class, c"org/fmod/FMODAudioDevice") { return -1; }
    note("the app's sound ends");
    0
}
