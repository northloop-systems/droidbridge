//! Call-scoped primitive arrays in the isolated native worker. Host array
//! pointers never leave JNI; exact results and writeback are validated.
use super::{State, Env, Handle, emit, read_name, g, MAX_CALLS, ptr, owner_state};
use super::super::write;
use core::sync::atomic::{AtomicBool, Ordering};

pub(super) fn diagnostic(message: &[u8]) { unsafe { write(2, message.as_ptr(), message.len()); } }

pub(super) struct Arrays {
    pub input: [i32; g::MAX_ARRAY_VALUES],
    pub output: [i32; g::MAX_ARRAY_VALUES],
    pub output_token: [u8; MAX_CALLS],
    pub output_class_token: [u8; MAX_CALLS],
    pub output_kind: usize,
    pub output_len: usize,
    pub allocated: bool,
    pub live: bool,
    pub class_live: bool,
}

impl Arrays {
    pub const fn new() -> Self {
        Self { input: [0; g::MAX_ARRAY_VALUES], output: [0; g::MAX_ARRAY_VALUES],
            output_token: [0; MAX_CALLS], output_class_token: [0; MAX_CALLS], output_kind: 0,
            output_len: 0, allocated: false, live: false, class_live: false }
    }
    pub fn reset(&mut self) {
        self.input.fill(0); self.output.fill(0);
        self.allocated = false; self.live = false; self.class_live = false;
        self.output_kind = 0; self.output_len = 0;
    }
}

pub(super) fn read_input(state: &mut State) -> Option<()> {
    if !matches!(state.packet.kind, g::REF_BYTE_ARRAY | g::REF_INT_ARRAY) { return Some(()); }
    let mut hex = [0u8; g::MAX_ARRAY_HEX + 1];
    let count = state.packet.args[0] as usize;
    let length = read_name(&mut hex)?;
    if g::array_hex_len(state.packet.kind, count)? != length { return None; }
    let step = if state.packet.kind == g::REF_BYTE_ARRAY { 2 } else { 8 };
    for (i, pair) in hex[..length].chunks_exact(step).enumerate() {
        state.arrays.input[i] = g::array_value(state.packet.kind, pair)?;
    }
    Some(())
}

#[derive(Clone, Copy)]
struct Access { kind: usize, len: usize, output: bool }

unsafe fn access(state: &mut State, array: Handle) -> Option<Access> {
    state.active_method?;
    if state.argument_live && matches!(state.packet.kind, g::REF_BYTE_ARRAY | g::REF_INT_ARRAY)
        && array == ptr::addr_of_mut!(state.argument_tokens[state.call]).cast() {
        return Some(Access { kind: state.packet.kind, len: state.packet.args[0] as usize, output: false });
    }
    if state.arrays.live && array == ptr::addr_of_mut!(state.arrays.output_token[state.call]).cast() {
        return Some(Access { kind: state.arrays.output_kind, len: state.arrays.output_len, output: true });
    }
    None
}

static mut EXTRA: [[u8;65536];32] = [[0;65536];32];
static mut SIZES: [i32;32] = [-1;32];
/// Frame depth of each live local reference, or -1 once it is gone.
static mut LOCALS: [i32;32] = [-1;32];
/// Local references belong to the thread that created them.
static mut THREADS: [i32;32] = [0;32];
static mut GLOBALS: [u32;32] = [0;32];
/// Unity's worker threads share this pool with the owner thread.
static LOCK: AtomicBool = AtomicBool::new(false);
struct Guard;
impl Drop for Guard { fn drop(&mut self) { LOCK.store(false, Ordering::Release); } }
fn lock() -> Guard {
    unsafe extern "C" { fn sched_yield() -> i32; }
    while LOCK.swap(true, Ordering::Acquire) { unsafe { sched_yield(); } }
    Guard
}
/// Allocate a zeroed array owned by the calling thread.
pub(super) unsafe fn temporary(length: i32, depth: i32) -> Handle {
    let _guard = lock();
    if (0..=65536).contains(&length) {
        if let Some(i) = (0..32).find(|&i| SIZES[i] < 0) {
            SIZES[i] = length;
            LOCALS[i] = depth;
            THREADS[i] = super::super::gettid();
            GLOBALS[i] = 0;
            let data = ptr::addr_of_mut!(EXTRA[i]).cast::<u8>();
            data.write_bytes(0, length as usize);
            return data.cast();
        }
    }
    diagnostic(b"Probe: temporary array unavailable\n");
    ptr::null_mut()
}
unsafe fn slot(h: Handle) -> Option<usize> {
    (0..32).find(|&i| ptr::addr_of_mut!(EXTRA[i]).cast() == h && SIZES[i]>=0)
}
/// Like the garbage collector, reclaim an array once nothing refers to it.
unsafe fn reclaim(i: usize) {
    if LOCALS[i] < 0 && GLOBALS[i] == 0 { SIZES[i] = -1; }
}
pub(super) unsafe fn retain_global(h: Handle) {
    let _guard = lock();
    if let Some(i) = slot(h) { GLOBALS[i] += 1; }
}
pub(super) unsafe fn release_global(h: Handle) {
    let _guard = lock();
    if let Some(i) = slot(h) { GLOBALS[i] = GLOBALS[i].saturating_sub(1); reclaim(i); }
}
pub(super) unsafe fn release_local(h: Handle) {
    let _guard = lock();
    if let Some(i) = slot(h) { LOCALS[i] = -1; reclaim(i); }
}
/// Locals created deeper than `depth` expire. The popped result survives in
/// the parent frame. A native return passes -1 to expire every local.
pub(super) unsafe fn expire_locals(depth: i32, result: Handle) {
    let _guard = lock();
    let thread = super::super::gettid();
    for i in 0..32 {
        if SIZES[i] < 0 || THREADS[i] != thread || LOCALS[i] <= depth { continue; }
        LOCALS[i] = if ptr::addr_of_mut!(EXTRA[i]).cast() == result { depth } else { -1 };
        reclaim(i);
    }
}
pub(super) unsafe fn extra(h: Handle) -> Option<i32> {
    if super::literal(h) { return Some(core::ffi::CStr::from_ptr(h.cast()).to_bytes().len() as i32); }
    if let Some(size) = super::trust::encoded(h) { return Some(size); }
    let _guard = lock();
    slot(h).map(|i| SIZES[i])
}
pub(super) unsafe extern "system" fn length(env: *mut Env, array: Handle) -> i32 {
    if let Some(size)=extra(array) {return size;}
    let Some(state) = owner_state(env) else { return -1; };
    if super::reflection::active(state) { return super::reflection::length(state, array); }
    if let Some(access) = access(state, array) { access.len as i32 }
    else { state.failed = true; -1 }
}

unsafe fn allocate(env: *mut Env, length: i32, kind: usize) -> Handle {
    let Some(state) = owner_state(env) else { return ptr::null_mut(); };
    let valid = state.active_method.and_then(|id| g::array_signature(state.plan.methods[id].signature))
        .is_some_and(|(_, output)| output == kind);
    let temporary = kind == g::REF_BYTE_ARRAY && state.active_method.is_some_and(|id| state.plan.methods[id].signature == 3);
    if temporary {
        if state.arrays.allocated || length < 0 || length as usize > state.arrays.output.len() {
            return self::temporary(length, super::DEPTH.load(Ordering::Relaxed) as i32);
        }
    }
    if !temporary && (!valid || state.arrays.allocated || usize::try_from(length).ok().and_then(|len| g::array_hex_len(kind, len)).is_none()) {
        state.failed = true;
        return ptr::null_mut();
    }
    state.arrays.allocated = true;
    state.arrays.live = true;
    state.arrays.output_kind = kind;
    state.arrays.output_len = length as usize;
    state.arrays.output[..length as usize].fill(0);
    ptr::addr_of_mut!(state.arrays.output_token[state.call]).cast()
}

pub(super) unsafe extern "system" fn new_byte(env: *mut Env, len: i32) -> Handle { allocate(env, len, g::REF_BYTE_ARRAY) }
pub(super) unsafe extern "system" fn new_int(env: *mut Env, len: i32) -> Handle { allocate(env, len, g::REF_INT_ARRAY) }

unsafe fn range(state: &mut State, array: Handle, start: i32, len: i32, kind: usize) -> Option<&mut [i32]> {
    let access = access(state, array)?;
    let start = usize::try_from(start).ok()?;
    let end = start.checked_add(usize::try_from(len).ok()?)?;
    if access.kind != kind || end > access.len { return None; }
    let values = if access.output { &mut state.arrays.output } else { &mut state.arrays.input };
    values.get_mut(start..end)
}

macro_rules! region {
    ($get:ident, $set:ident, $kind:expr, $elem:ty) => {
        pub(super) unsafe extern "system" fn $get(env: *mut Env, array: Handle, start: i32, len: i32, out: *mut $elem) {
            let Some(state) = owner_state(env) else { return; };
            if len != 0 && out.is_null() { state.failed = true; return; }
            if let Some(size) = extra(array) {
                if $kind != g::REF_BYTE_ARRAY || start < 0 || len < 0 || start.checked_add(len).is_none_or(|end| end > size) {
                    diagnostic(b"DDB JNI array region refused: bounds or type\n"); state.failed = true; return;
                }
                for i in 0..len as usize { out.add(i).write(array.cast::<i8>().add(start as usize + i).read() as $elem); }
                return;
            }
            let Some(values) = range(state, array, start, len, $kind) else {
                diagnostic(b"DDB JNI array region refused: bounds or type\n"); state.failed = true; return;
            };
            for (i, &value) in values.iter().enumerate() { out.add(i).write(value as $elem); }
        }
        pub(super) unsafe extern "system" fn $set(env: *mut Env, array: Handle, start: i32, len: i32, input: *const $elem) {
            let Some(state) = owner_state(env) else { return; };
            if len != 0 && input.is_null() { state.failed = true; return; }
            let Some(values) = range(state, array, start, len, $kind) else {
                diagnostic(b"DDB JNI array region refused: bounds or type\n"); state.failed = true; return;
            };
            for (i, value) in values.iter_mut().enumerate() { *value = input.add(i).read() as i32; }
        }
    };
}
region!(get_byte_region, set_byte_region, g::REF_BYTE_ARRAY, i8);
region!(get_int_region, set_int_region, g::REF_INT_ARRAY, i32);

fn number(mut n: usize) -> bool {
    let mut out = [0u8; 20];
    let mut pos = out.len();
    loop {
        pos -= 1; out[pos] = b'0' + (n % 10) as u8; n /= 10;
        if n == 0 { break; }
    }
    emit(&out[pos..])
}

fn payload(kind: usize, data: &[i32]) -> bool {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let Some(length) = g::array_hex_len(kind, data.len()) else { return false; };
    let mut hex = [0u8; g::MAX_ARRAY_HEX + 1];
    let step = if kind == g::REF_BYTE_ARRAY { 2 } else { 8 };
    for (value, target) in data.iter().zip(hex[..length].chunks_exact_mut(step)) {
        let raw = value.to_be_bytes();
        for (b, pair) in raw[4-step/2..].iter().zip(target.chunks_exact_mut(2)) {
            pair[0] = DIGITS[(b >> 4) as usize]; pair[1] = DIGITS[(b & 15) as usize];
        }
    }
    hex[length] = b'\n';
    emit(&hex[..length+1])
}

pub(super) unsafe fn receipt(state: &mut State, result: Handle, signature: usize) -> Option<()> {
    let (input, output) = g::array_signature(signature)?;
    let input_len = if input != 0 && state.packet.kind == input { state.packet.args[0] as usize } else { 0 };
    let (kind, result_len) = if output == 0 {
        if !result.is_null() { return None; }
        (g::ARRAY_VOID, 0)
    } else if result.is_null() {
        (g::ARRAY_NULL, 0)
    } else {
        let Some(access) = access(state, result) else {
            diagnostic(b"DDB JNI array return refused: stale or wrong local array reference\n");
            return None;
        };
        if access.kind != output {
            diagnostic(b"DDB JNI array return refused: wrong array type\n");
            return None;
        }
        let kind = if access.output {
            if output == g::REF_BYTE_ARRAY { g::ARRAY_NEW_BYTE } else { g::ARRAY_NEW_INT }
        } else { g::ARRAY_INPUT };
        (kind, access.len)
    };
    let receipt = g::ArrayReceipt { kind, result_len, input_len };
    if !receipt.valid(signature, state.packet) || state.failed
        || !emit(b"GENERAL_ARRAY_RESULT ") || !number(kind) || !emit(b" ") || !number(result_len)
        || !emit(b" ") || !number(input_len) || !emit(b"\n") {
        return None;
    }
    if input != 0 && state.packet.kind == input && !payload(input, &state.arrays.input[..input_len]) { return None; }
    if matches!(kind, g::ARRAY_NEW_BYTE | g::ARRAY_NEW_INT) && !payload(output, &state.arrays.output[..result_len]) { return None; }
    Some(())
}
