//! Java arrays of bytes and numbers. The ones that a call passes or returns go to
//! the other side and belong to that call. All others are memory here.
use super::{super::{bytes, complain}, g, log::note, owner_state, pool, references::Ref, reflection, threads, trust, wire, Env, Handle, State};
use core::{cell::UnsafeCell, ptr::null_mut, slice::{from_raw_parts, from_raw_parts_mut}, sync::atomic::{AtomicUsize, Ordering}};
use ddb_system::{thread, Mutex};

/// Arrays of one call. Bytes are also kept as numbers.
pub(super) struct Arrays {
    input: [i32; g::MAX_ARRAY_VALUES],
    output: [i32; g::MAX_ARRAY_VALUES],
    /// What the app made, to return it, or 0.
    pub output_kind: usize,
    output_len: usize,
    /// What GetByteArrayElements gives of `output`.
    elements: [i8; g::MAX_ARRAY_VALUES],
}
impl Arrays {
    pub const fn new() -> Self { Self { input: [0; g::MAX_ARRAY_VALUES], output: [0; g::MAX_ARRAY_VALUES], output_kind: 0, output_len: 0, elements: [0; g::MAX_ARRAY_VALUES] } }
    pub fn clear(&mut self) { (self.output_kind, self.output_len) = (0, 0); }
}
/// Read the argument of a call.
pub(super) fn receive(state: &mut State) -> Option<()> {
    let (kind, count) = (state.packet.kind, state.packet.args[0] as usize);
    let mut hex = [0; g::MAX_ARRAY_HEX + 1];
    let line = wire::line(&mut hex)?;
    if g::array_hex_len(kind, count)? != line.len() { return None; }
    for (value, digits) in state.arrays.input.iter_mut().zip(line.chunks_exact(if kind == g::REF_BYTE_ARRAY { 2 } else { 8 })) { *value = g::array_value(kind, digits)?; }
    Some(())
}

/// An array of this call: its kind and what is in it.
fn values(state: &mut State, array: Handle) -> Option<(usize, &mut [i32])> {
    match state.references.find(array)? {
        Ref::Argument if matches!(state.packet.kind, g::REF_BYTE_ARRAY | g::REF_INT_ARRAY) => Some((state.packet.kind, &mut state.arrays.input[..state.packet.args[0] as usize])),
        Ref::Array => Some((state.arrays.output_kind, &mut state.arrays.output[..state.arrays.output_len])),
        _ => None,
    }
}

const EXTRAS: usize = 32;
const LARGEST: usize = 65536;
/// Arrays that the app writes to by itself. The address of one is also the
/// object, so nothing here refers to their contents.
struct Memory(UnsafeCell<[[u8; LARGEST]; EXTRAS]>);
// SAFETY: Only the app uses an array while it has it, as with Java's own.
unsafe impl Sync for Memory {}
static MEMORY: Memory = Memory(UnsafeCell::new([[0; LARGEST]; EXTRAS]));
#[derive(Clone, Copy)]
struct Extra {
    /// Negative while nobody has it.
    size: i32,
    /// Frame depth of the local reference, or -1 once it is gone. It belongs
    /// to the thread that created it.
    local: i32, thread: i32, globals: u32,
}
/// Unity's worker threads share these with the owner thread.
static ARRAYS: Mutex<[Extra; EXTRAS]> = Mutex::new([Extra { size: -1, local: -1, thread: 0, globals: 0 }; EXTRAS]);
fn data(i: usize) -> *mut u8 { MEMORY.0.get().cast::<u8>().wrapping_add(i * LARGEST) }
/// Allocate a zeroed array owned by the calling thread.
pub(super) fn temporary(length: i32, depth: i32) -> Handle {
    let mut arrays = ARRAYS.lock();
    if (0..=LARGEST as i32).contains(&length) {
        if let Some(i) = arrays.iter().position(|a| a.size < 0) {
            arrays[i] = Extra { size: length, local: depth, thread: thread(), globals: 0 };
            // SAFETY: It is that large, and nobody has it.
            unsafe { data(i).write_bytes(0, length as usize); }
            return data(i).cast();
        }
    }
    note("there is no room for another array");
    null_mut()
}
fn slot(arrays: &[Extra], h: Handle) -> Option<usize> {
    let offset = (h as usize).checked_sub(data(0) as usize)?;
    (offset % LARGEST == 0 && arrays.get(offset / LARGEST)?.size >= 0).then_some(offset / LARGEST)
}
impl Extra {
    /// Like the garbage collector, reclaim an array once nothing refers to it.
    fn reclaim(&mut self) { if self.local < 0 && self.globals == 0 { self.size = -1; } }
}
pub(super) fn retain_global(h: Handle) {
    let mut arrays = ARRAYS.lock();
    if let Some(i) = slot(&arrays[..], h) { arrays[i].globals += 1; }
}
pub(super) fn release_global(h: Handle) {
    let mut arrays = ARRAYS.lock();
    if let Some(i) = slot(&arrays[..], h) { arrays[i].globals = arrays[i].globals.saturating_sub(1); arrays[i].reclaim(); }
}
pub(super) fn release_local(h: Handle) {
    let mut arrays = ARRAYS.lock();
    if let Some(i) = slot(&arrays[..], h) { arrays[i].local = -1; arrays[i].reclaim(); }
}
/// Locals created deeper than `depth` expire. The popped result survives in
/// the parent frame. A native return passes -1 to expire every local.
pub(super) fn expire_locals(depth: i32, result: Handle) {
    let thread = thread();
    for (i, array) in ARRAYS.lock().iter_mut().enumerate() {
        if array.size < 0 || array.thread != thread || array.local <= depth { continue; }
        array.local = if data(i).cast() == result { depth } else { -1 };
        array.reclaim();
    }
}
/// The size of a byte array that is not of one call. Strings and certificates are
/// also their own arrays.
pub(super) unsafe fn extra(h: Handle) -> Option<i32> {
    if pool::contains(h) { return Some(bytes(h.cast()).len() as i32); }
    if let Some(size) = trust::encoded(h) { return Some(size); }
    let arrays = ARRAYS.lock();
    slot(&arrays[..], h).map(|i| arrays[i].size)
}
/// Frames of the app's main thread. Only these arrays end with one.
static DEPTH: AtomicUsize = AtomicUsize::new(0);
const DEEPEST: usize = 8;
pub(super) unsafe extern "system" fn push_frame(env: *mut Env, capacity: i32) -> i32 {
    if !threads::owner_env(env) || !(0..=128).contains(&capacity) || DEPTH.load(Ordering::Relaxed) >= DEEPEST { return -1; }
    DEPTH.fetch_add(1, Ordering::Relaxed);
    0
}
pub(super) unsafe extern "system" fn pop_frame(env: *mut Env, result: Handle) -> Handle {
    if !threads::owner_env(env) || DEPTH.load(Ordering::Relaxed) == 0 { return null_mut(); }
    expire_locals(DEPTH.fetch_sub(1, Ordering::Relaxed) as i32 - 1, result);
    result
}

pub(super) unsafe extern "system" fn length(env: *mut Env, array: Handle) -> i32 {
    if let Some(size) = extra(array) { return size; }
    let Some(state) = owner_state(env) else { return -1; };
    if reflection::active(state) { return reflection::length(state, array); }
    if let Some((_, values)) = values(state, array) { return values.len() as i32; }
    state.refuse("GetArrayLength of an unknown array");
    -1
}
unsafe fn new(env: *mut Env, length: i32, kind: usize) -> Handle {
    let Some(state) = owner_state(env) else { return null_mut(); };
    let signature = state.active_method.map(|id| state.plan.methods[id].signature);
    // While it draws, the app makes arrays for itself.
    if signature == Some(3) && kind == g::REF_BYTE_ARRAY { return temporary(length, DEPTH.load(Ordering::Relaxed) as i32); }
    let returned = signature.and_then(g::array_signature).is_some_and(|(_, output)| output == kind);
    let length = usize::try_from(length).ok().filter(|l| g::array_hex_len(kind, *l).is_some());
    let Some(length) = length.filter(|_| returned && state.arrays.output_kind == 0) else {
        state.refuse("a new array that the call does not return");
        return null_mut();
    };
    (state.arrays.output_kind, state.arrays.output_len) = (kind, length);
    state.arrays.output[..length].fill(0);
    state.references.open(Ref::Array)
}
pub(super) unsafe extern "system" fn new_byte(env: *mut Env, length: i32) -> Handle { new(env, length, g::REF_BYTE_ARRAY) }
pub(super) unsafe extern "system" fn new_int(env: *mut Env, length: i32) -> Handle { new(env, length, g::REF_INT_ARRAY) }

/// The array that the app made in this call, if it is one of bytes.
unsafe fn made(env: *mut Env, array: Handle) -> Option<&'static mut Arrays> {
    let state = owner_state(env)?;
    (state.references.find(array) == Some(Ref::Array) && state.arrays.output_kind == g::REF_BYTE_ARRAY).then_some(&mut state.arrays)
}
pub(super) unsafe extern "system" fn elements(env: *mut Env, array: Handle, copy: *mut u8) -> *mut i8 {
    let (elements, copied) = if extra(array).is_some() { (array.cast(), 0) } else {
        let Some(arrays) = made(env, array) else { return null_mut(); };
        for (to, from) in arrays.elements.iter_mut().zip(&arrays.output[..arrays.output_len]) { *to = *from as i8; }
        (arrays.elements.as_mut_ptr(), 1)
    };
    if !copy.is_null() { copy.write(copied); }
    elements
}
pub(super) unsafe extern "system" fn release_elements(env: *mut Env, array: Handle, elements: *mut i8, mode: i32) {
    /// Forget the elements instead of writing them back.
    const ABORT: i32 = 2;
    if extra(array).is_some() || mode == ABORT { return; }
    let Some(arrays) = made(env, array).filter(|a| a.elements.as_ptr() == elements.cast_const()) else { return; };
    for (to, from) in arrays.output[..arrays.output_len].iter_mut().zip(&arrays.elements) { *to = i32::from(*from); }
}

fn range(start: i32, count: i32, length: usize) -> Option<core::ops::Range<usize>> {
    let start = usize::try_from(start).ok()?;
    let end = start.checked_add(usize::try_from(count).ok()?)?;
    (end <= length).then_some(start..end)
}
/// Part of an array that is memory here.
pub(super) unsafe fn part(array: Handle, start: i32, count: i32) -> Option<*mut i8> {
    range(start, count, extra(array)? as usize).map(|r| array.cast::<i8>().add(r.start))
}
/// Whether the app may write to one. Strings and certificates never change.
pub(super) fn writable(array: Handle) -> bool { !pool::contains(array) && trust::encoded(array).is_none() }

macro_rules! region { ($get:ident, $set:ident, $kind:expr, $number:ty) => {
    pub(super) unsafe extern "system" fn $get(env: *mut Env, array: Handle, start: i32, count: i32, to: *mut $number) {
        let Some(state) = owner_state(env) else { return; };
        let done = (|| {
            if count == 0 { return Some(()); }
            if to.is_null() || count < 0 { return None; }
            if extra(array).is_some() {
                if $kind != g::REF_BYTE_ARRAY { return None; }
                core::ptr::copy(part(array, start, count)?, to.cast::<i8>(), count as usize);
                return Some(());
            }
            let (_, values) = values(state, array).filter(|v| v.0 == $kind)?;
            let from = &values[range(start, count, values.len())?];
            for (to, from) in from_raw_parts_mut(to, from.len()).iter_mut().zip(from) { *to = *from as $number; }
            Some(())
        })();
        if done.is_none() { state.refuse("a part of an array that is not there"); }
    }
    pub(super) unsafe extern "system" fn $set(env: *mut Env, array: Handle, start: i32, count: i32, from: *const $number) {
        let Some(state) = owner_state(env) else { return; };
        let done = (|| {
            if count == 0 { return Some(()); }
            if from.is_null() || count < 0 { return None; }
            if extra(array).is_some() {
                if $kind != g::REF_BYTE_ARRAY || !writable(array) { return None; }
                core::ptr::copy(from.cast::<i8>(), part(array, start, count)?, count as usize);
                return Some(());
            }
            let (_, values) = values(state, array).filter(|v| v.0 == $kind)?;
            let range = range(start, count, values.len())?;
            #[allow(clippy::unnecessary_cast)]
            for (to, from) in values[range].iter_mut().zip(from_raw_parts(from, count as usize)) { *to = *from as i32; }
            Some(())
        })();
        if done.is_none() { state.refuse("a part of an array that is not there"); }
    }
} }
region!(get_byte_region, set_byte_region, g::REF_BYTE_ARRAY, i8);
region!(get_int_region, set_int_region, g::REF_INT_ARRAY, i32);

fn send(kind: usize, values: &[i32]) -> bool {
    wire::hex(values.iter().flat_map(|v| v.to_be_bytes().into_iter().skip(if kind == g::REF_BYTE_ARRAY { 3 } else { 0 })))
}
/// Tell the other side which array a method returned, and what is in it and in the
/// argument now.
pub(super) fn receipt(state: &mut State, returned: Handle, signature: usize) -> Option<()> {
    let (input, output) = g::array_signature(signature)?;
    let input_len = if input != 0 && state.packet.kind == input { state.packet.args[0] as usize } else { 0 };
    let (kind, result_len) = if output == 0 { (g::ARRAY_VOID, 0) } else if returned.is_null() { (g::ARRAY_NULL, 0) } else {
        let new = state.references.find(returned) == Some(Ref::Array);
        let Some((_, values)) = values(state, returned).filter(|v| v.0 == output) else {
            complain("The app returned an array that this call does not have");
            return None;
        };
        (if !new { g::ARRAY_INPUT } else if output == g::REF_BYTE_ARRAY { g::ARRAY_NEW_BYTE } else { g::ARRAY_NEW_INT }, values.len())
    };
    let receipt = g::ArrayReceipt { kind, result_len, input_len };
    let made = matches!(kind, g::ARRAY_NEW_BYTE | g::ARRAY_NEW_INT);
    (receipt.valid(signature, state.packet) && wire::say(format_args!("GENERAL_ARRAY_RESULT {kind} {result_len} {input_len}"))
        && (input == 0 || state.packet.kind != input || send(input, &state.arrays.input[..input_len]))
        && (!made || send(output, &state.arrays.output[..result_len]))).then_some(())
}
