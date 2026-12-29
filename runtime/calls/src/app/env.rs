//! The functions of `JNIEnv`. Each asks the thread's partner, which has a real one. Only what
//! needs memory of the app is done here: Java's strings and arrays are copied.
use super::{bytes, free, give_up, malloc, registers::{variadic, List, Values}, shapes, shared, threads::{self, ask}};
use crate::link::{ask, at, jni::*, PAYLOAD};
use core::{ffi::{c_char, c_void}, ptr, slice};

type Env = *const c_void;
type Object = u64;
type Id = u64;

/// Numbers and fractions come in different registers.
trait Value { fn from(bits: u64) -> Self; fn bits(self) -> u64; }
impl Value for u64 { fn from(bits: u64) -> Self { bits } fn bits(self) -> u64 { self } }
impl Value for f32 { fn from(bits: u64) -> Self { f32::from_bits(bits as u32) } fn bits(self) -> u64 { self.to_bits().into() } }
impl Value for f64 { fn from(bits: u64) -> Self { f64::from_bits(bits) } fn bits(self) -> u64 { self.to_bits() } }

/// Those that have nothing but numbers. Some take fewer than four; the rest means nothing then.
extern "C" fn plain<const FUNCTION: usize>(_: Env, a: u64, b: u64, c: u64, d: u64) -> u64 { number(FUNCTION, [a, b, c, d]) }
fn number(function: usize, [a, b, c, d]: [u64; 4]) -> u64 { ask(ask::PLAIN, &[function as u64, a, b, c, d], &[]).0[0] }

/// Send a request with any amount of data.
fn ask_long(what: u32, numbers: &[u64], mut data: &[u8]) -> u64 {
    while data.len() > PAYLOAD {
        ask(ask::MORE, &[], &[&data[..PAYLOAD]]);
        data = &data[PAYLOAD..];
    }
    ask(what, numbers, &[data]).0[0]
}
/// Memory for the app, which gives it back later.
fn block(size: usize) -> *mut u8 {
    // SAFETY: The size is not zero.
    let new = unsafe { malloc(size.max(1)) }.cast::<u8>();
    if new.is_null() { give_up(format_args!("DDB no memory for {size} bytes of Java")); }
    new
}
/// # Safety
/// The place is null or there for this.
unsafe fn say_copied(to: *mut u8) {
    // SAFETY: The caller promises this.
    if !to.is_null() { unsafe { to.write(1); } }
}

// Classes and their members

extern "C" fn define_class(_: Env, name: *const c_char, _: Object, _: *const u8, _: i32) -> Object {
    // SAFETY: JNI says that this is text or null.
    let name = unsafe { bytes(name) };
    super::complain(format_args!("DDB the app wants to make the class {}", core::str::from_utf8(name).unwrap_or("?")));
    0
}
unsafe extern "C" fn find_class(_: Env, name: *const c_char) -> Object {
    // SAFETY: JNI says that this is text.
    ask(ask::FIND_CLASS, &[], &[unsafe { bytes(name) }]).0[0]
}
unsafe extern "C" fn member<const FUNCTION: usize>(_: Env, class: Object, name: *const c_char, signature: *const c_char) -> Id {
    // SAFETY: JNI says that both are texts.
    let (name, signature) = unsafe { (bytes(name), bytes(signature)) };
    let [found, _] = ask(ask::MEMBER, &[FUNCTION as u64, class], &[name, &[0], signature]).0;
    if matches!(FUNCTION, GET_METHOD | GET_STATIC_METHOD) { shapes::remember(found, signature); }
    found
}
extern "C" fn from_reflected_method(_: Env, method: Object) -> Id {
    let ([found, _], channel) = ask(ask::REFLECTED, &[method], &[]);
    shapes::remember(found, channel.payload());
    found
}
unsafe extern "C" fn throw_new(_: Env, class: Object, message: *const c_char) -> i32 {
    // SAFETY: JNI says that this is text or null.
    let text = unsafe { bytes(message) };
    ask(ask::THROW, &[class, (!message.is_null()).into()], &[&text[..text.len().min(PAYLOAD)]]).0[0] as i32
}
unsafe extern "C" fn fatal_error(_: Env, message: *const c_char) {
    // SAFETY: As above.
    give_up(format_args!("DDB the app gives up: {}", core::str::from_utf8(unsafe { bytes(message) }).unwrap_or("?")))
}
#[repr(C)]
struct Native { name: *const c_char, signature: *const c_char, function: *const c_void }
unsafe extern "C" fn register_natives(_: Env, class: Object, natives: *const Native, count: i32) -> i32 {
    if count <= 0 { return 0; }
    // SAFETY: JNI says that there are that many.
    for native in unsafe { slice::from_raw_parts(natives, count as usize) } {
        // SAFETY: As above, with texts.
        let (name, signature) = unsafe { (bytes(native.name), bytes(native.signature)) };
        let failed = ask(ask::REGISTER, &[class, native.function.addr() as u64], &[name, &[0], signature]).0[0] as i32;
        if failed != 0 { return failed; }
    }
    0
}
unsafe extern "C" fn get_vm(_: Env, out: *mut *const c_void) -> i32 {
    // SAFETY: JNI says that there is room.
    unsafe { out.write(threads::vm()); }
    0
}

// Calls of methods. The function is always the one of the three that takes `jvalue`s.

fn call(function: usize, object: Object, class: Object, method: Id, values: &Values) -> u64 {
    ask(ask::METHOD, &[function as u64, object, method, class], &[values.bytes()]).0[0]
}
fn kinds(method: Id) -> &'static [u8] {
    shapes::find(method).unwrap_or_else(|| give_up(format_args!("DDB the app calls a method that it did not look up")))
}
unsafe extern "C" fn listed<R: Value, const FUNCTION: usize>(_: Env, object: Object, method: Id, list: *mut List) -> R {
    // SAFETY: JNI says that these are the method's arguments.
    R::from(call(FUNCTION, object, 0, method, &unsafe { Values::listed(kinds(method), &mut *list) }))
}
unsafe extern "C" fn given<R: Value, const FUNCTION: usize>(_: Env, object: Object, method: Id, values: *const u64) -> R {
    // SAFETY: As above.
    R::from(call(FUNCTION, object, 0, method, &unsafe { Values::given(kinds(method), values) }))
}
unsafe extern "C" fn listed_of<R: Value, const FUNCTION: usize>(_: Env, object: Object, class: Object, method: Id, list: *mut List) -> R {
    // SAFETY: As above.
    R::from(call(FUNCTION, object, class, method, &unsafe { Values::listed(kinds(method), &mut *list) }))
}
unsafe extern "C" fn given_of<R: Value, const FUNCTION: usize>(_: Env, object: Object, class: Object, method: Id, values: *const u64) -> R {
    // SAFETY: As above.
    R::from(call(FUNCTION, object, class, method, &unsafe { Values::given(kinds(method), values) }))
}
/// The number of the function for this result, of the three that takes `jvalue`s.
const fn third(first: usize, kind: usize) -> usize { first + kind * 3 + 2 }

variadic! { 3 "rcx" "x3":
    ddb_new_object => listed::<u64, { NEW_OBJECT + 2 }>;
    ddb_call_l => listed::<u64, { third(CALL, 0) }>;
    ddb_call_z => listed::<u64, { third(CALL, 1) }>;
    ddb_call_b => listed::<u64, { third(CALL, 2) }>;
    ddb_call_c => listed::<u64, { third(CALL, 3) }>;
    ddb_call_s => listed::<u64, { third(CALL, 4) }>;
    ddb_call_i => listed::<u64, { third(CALL, 5) }>;
    ddb_call_j => listed::<u64, { third(CALL, 6) }>;
    ddb_call_f => listed::<f32, { third(CALL, 7) }>;
    ddb_call_d => listed::<f64, { third(CALL, 8) }>;
    ddb_call_v => listed::<u64, { third(CALL, 9) }>;
    ddb_static_l => listed::<u64, { third(CALL_STATIC, 0) }>;
    ddb_static_z => listed::<u64, { third(CALL_STATIC, 1) }>;
    ddb_static_b => listed::<u64, { third(CALL_STATIC, 2) }>;
    ddb_static_c => listed::<u64, { third(CALL_STATIC, 3) }>;
    ddb_static_s => listed::<u64, { third(CALL_STATIC, 4) }>;
    ddb_static_i => listed::<u64, { third(CALL_STATIC, 5) }>;
    ddb_static_j => listed::<u64, { third(CALL_STATIC, 6) }>;
    ddb_static_f => listed::<f32, { third(CALL_STATIC, 7) }>;
    ddb_static_d => listed::<f64, { third(CALL_STATIC, 8) }>;
    ddb_static_v => listed::<u64, { third(CALL_STATIC, 9) }>;
}
variadic! { 4 "r8" "x4":
    ddb_exact_l => listed_of::<u64, { third(CALL_NONVIRTUAL, 0) }>;
    ddb_exact_z => listed_of::<u64, { third(CALL_NONVIRTUAL, 1) }>;
    ddb_exact_b => listed_of::<u64, { third(CALL_NONVIRTUAL, 2) }>;
    ddb_exact_c => listed_of::<u64, { third(CALL_NONVIRTUAL, 3) }>;
    ddb_exact_s => listed_of::<u64, { third(CALL_NONVIRTUAL, 4) }>;
    ddb_exact_i => listed_of::<u64, { third(CALL_NONVIRTUAL, 5) }>;
    ddb_exact_j => listed_of::<u64, { third(CALL_NONVIRTUAL, 6) }>;
    ddb_exact_f => listed_of::<f32, { third(CALL_NONVIRTUAL, 7) }>;
    ddb_exact_d => listed_of::<f64, { third(CALL_NONVIRTUAL, 8) }>;
    ddb_exact_v => listed_of::<u64, { third(CALL_NONVIRTUAL, 9) }>;
}

// Fields

extern "C" fn get_field<R: Value, const FUNCTION: usize>(_: Env, object: Object, field: Id) -> R {
    R::from(ask(ask::GET_FIELD, &[FUNCTION as u64, object, field], &[]).0[0])
}
extern "C" fn set_field<V: Value, const FUNCTION: usize>(_: Env, object: Object, field: Id, value: V) {
    ask(ask::SET_FIELD, &[FUNCTION as u64, object, field, value.bits()], &[]);
}

// Strings

unsafe extern "C" fn new_string(_: Env, text: *const u16, length: i32) -> Object {
    // SAFETY: JNI says that there are that many letters, which can be read as bytes.
    let bytes = if text.is_null() { &[][..] } else { unsafe { slice::from_raw_parts(text.cast::<u8>(), length.max(0) as usize * 2) } };
    ask_long(ask::NEW_STRING, &[], bytes)
}
unsafe extern "C" fn new_string_utf(_: Env, text: *const c_char) -> Object {
    if text.is_null() { return 0; }
    // SAFETY: JNI says that this is text.
    ask_long(ask::NEW_STRING_UTF, &[], unsafe { bytes(text) })
}
unsafe extern "C" fn string_region(_: Env, text: Object, start: i32, count: i32, to: *mut u16) {
    // SAFETY: JNI says that there is room.
    unsafe { read_all(ask::STRING_PART, [text, 0], start, count, 2, to.cast()); }
}
extern "C" fn string_chars(_: Env, text: Object, copied: *mut u8) -> *mut u16 {
    let length = number(STRING_LENGTH, [text, 0, 0, 0]) as i32;
    let to = block((length as usize + 1) * 2).cast::<u16>();
    // SAFETY: There is room for that many letters and a zero.
    unsafe {
        read_all(ask::STRING_PART, [text, 0], 0, length, 2, to.cast());
        to.add(length as usize).write(0);
        say_copied(copied);
    }
    to
}
/// So many letters stand for all of them.
const ALL: u64 = i64::MAX as u64;
/// # Safety
/// The place has room for what is asked for.
unsafe fn read_utf(text: Object, start: i32, count: i64, place: impl FnOnce(usize) -> *mut u8) -> *mut u8 {
    let (mut done, mut total, mut to, mut place) = (0, 0, ptr::null_mut::<u8>(), Some(place));
    loop {
        let ([whole, _], channel) = ask(ask::STRING_PART_UTF, &[text, start as u64, count as u64, done as u64], &[]);
        if let Some(place) = place.take() { total = whole as usize; to = place(total); }
        let part = channel.payload();
        // SAFETY: Together this is not more than the first answer said.
        unsafe { ptr::copy_nonoverlapping(part.as_ptr(), to.add(done), part.len().min(total - done)); }
        done += part.len();
        if done >= total || part.is_empty() { return to; }
    }
}
unsafe extern "C" fn string_utf_region(_: Env, text: Object, start: i32, count: i32, to: *mut u8) {
    // SAFETY: JNI says that there is room, also for a zero.
    unsafe { read_utf(text, start, count.into(), |total| { to.add(total).write(0); to }); }
}
extern "C" fn string_utf_length(_: Env, text: Object) -> i32 { ask(ask::STRING_PART_UTF, &[text, 0, ALL, u64::MAX], &[]).0[0] as i32 }
extern "C" fn string_utf_chars(_: Env, text: Object, copied: *mut u8) -> *mut u8 {
    // SAFETY: The block has room for that much and a zero.
    unsafe {
        say_copied(copied);
        read_utf(text, 0, ALL as i64, |total| { let to = block(total + 1); to.add(total).write(0); to })
    }
}
unsafe extern "C" fn release_string(_: Env, _: Object, chars: *mut c_void) {
    // SAFETY: JNI says that this comes from one of the functions above.
    unsafe { free(chars); }
}

// Arrays

/// Read a part of a string or an array. Returns whether there is such a part.
///
/// # Safety
/// The place has room for it.
unsafe fn read_all(what: u32, [first, second]: [u64; 2], start: i32, count: i32, size: usize, to: *mut u8) -> bool {
    let (mut done, total) = (0, count.max(0) as usize * size);
    loop {
        let ([failed, _], channel) = ask(what, &[first, second, start as u64, count as u64, (done / size) as u64], &[]);
        if failed != 0 { return false; }
        let part = channel.payload();
        // SAFETY: The caller promises that there is room, and this stays within it.
        unsafe { ptr::copy_nonoverlapping(part.as_ptr(), to.add(done), part.len().min(total - done)); }
        done += part.len();
        if done >= total || part.is_empty() { return true; }
    }
}
/// # Safety
/// There is as much as this says.
unsafe fn write_all(array: Object, kind: usize, start: i32, count: i32, from: *const u8) {
    let (size, mut done) = (SIZES[kind - 1], 0);
    // SAFETY: The caller promises this.
    let all = if count <= 0 { &[][..] } else { unsafe { slice::from_raw_parts(from, count as usize * size) } };
    loop {
        let part = &all[done..all.len().min(done + PAYLOAD)];
        let failed = ask(ask::ARRAY_SET, &[array, kind as u64, start as u64, count as u64, (done / size) as u64], &[part]).0[0];
        done += part.len();
        if failed != 0 || done >= all.len() { return; }
    }
}
unsafe extern "C" fn get_region<const KIND: usize>(_: Env, array: Object, start: i32, count: i32, to: *mut u8) {
    // SAFETY: JNI says that there is room.
    unsafe { read_all(ask::ARRAY_GET, [array, KIND as u64], start, count, SIZES[KIND - 1], to); }
}
unsafe extern "C" fn set_region<const KIND: usize>(_: Env, array: Object, start: i32, count: i32, from: *const u8) {
    // SAFETY: JNI says that there is this much.
    unsafe { write_all(array, KIND, start, count, from); }
}
/// What the app gets to work with has this before it.
#[repr(C, align(16))]
struct Header { kind: usize, count: i32 }
fn elements_of(array: Object, kind: usize, copied: *mut u8) -> *mut u8 {
    let count = number(ARRAY_LENGTH, [array, 0, 0, 0]) as i32;
    let size = SIZES[kind - 1];
    let start = block(size_of::<Header>() + count as usize * size);
    // SAFETY: The block has room for the header and all elements.
    unsafe {
        start.cast::<Header>().write(Header { kind, count });
        let to = start.add(size_of::<Header>());
        read_all(ask::ARRAY_GET, [array, kind as u64], 0, count, size, to);
        say_copied(copied);
        to
    }
}
extern "C" fn array_elements<const KIND: usize>(_: Env, array: Object, copied: *mut u8) -> *mut u8 { elements_of(array, KIND, copied) }
extern "C" fn array_critical(_: Env, array: Object, copied: *mut u8) -> *mut u8 { elements_of(array, ask(ask::ARRAY_KIND, &[array], &[]).0[0] as usize, copied) }
unsafe extern "C" fn release_array(_: Env, array: Object, elements: *mut u8, mode: i32) {
    const ONLY_WRITE: i32 = 1;
    const ONLY_FREE: i32 = 2;
    if elements.is_null() { return; }
    // SAFETY: JNI says that this comes from one of the functions above, which put a header there.
    unsafe {
        let start = elements.sub(size_of::<Header>()).cast::<Header>();
        let Header { kind, count } = start.read();
        if mode != ONLY_FREE { write_all(array, kind, 0, count, elements); }
        if mode != ONLY_WRITE { free(start.cast()); }
    }
}

// Memory for both

extern "C" fn new_buffer(_: Env, address: *mut c_void, size: i64) -> Object {
    if address.is_null() || size < 0 { return 0; }
    let address = address.expose_provenance() as u64;
    // SAFETY: JNI says that this is memory of the app, and it gives it to Java now.
    unsafe { shared::share(address, size as u64); }
    ask(ask::BUFFER_NEW, &[address, size as u64], &[]).0[0]
}
extern "C" fn buffer_address(_: Env, buffer: Object) -> *mut c_void {
    ptr::with_exposed_provenance_mut(match ask(ask::BUFFER_ADDRESS, &[buffer], &[]).0 {
        [at::ARENA, place] => shared::arena() + place as usize,
        [at::APP, place] => place as usize,
        _ => 0,
    })
}

#[repr(C)]
#[allow(dead_code)] // The app reads it.
struct Table([*const c_void; FUNCTIONS]);
// SAFETY: It never changes.
unsafe impl Sync for Table {}
#[repr(C)]
#[allow(dead_code)] // The app reads it.
struct Pointer(*const Table);
// SAFETY: As above.
unsafe impl Sync for Pointer {}
/// What the app gets as `JNIEnv *`. It is the same for all threads, which `threads.rs` tells apart.
pub fn pointer() -> *const c_void { ptr::from_ref(&POINTER).cast() }
static POINTER: Pointer = Pointer(&TABLE);

static TABLE: Table = Table({
    let mut all = [ptr::null(); FUNCTIONS];
    macro_rules! plain { ($($number:literal)*) => { $(all[$number] = plain::<$number> as *const c_void;)* }; }
    plain!(4 8 9 10 11 12 13 15 16 17 19 20 21 22 23 24 25 26 27 31 32 164 171 172 173 174 175 176 177 178 179 180 181 182 216 217 218 226 227 228 231 232);
    // The four for each type; for `void` there are only the calls.
    macro_rules! calls { ($($kind:literal $type:ty: $call:ident $exact:ident $fixed:ident;)*) => { $(
        all[CALL + $kind * 3] = $call as *const c_void;
        all[CALL + $kind * 3 + 1] = listed::<$type, { third(CALL, $kind) }> as *const c_void;
        all[CALL + $kind * 3 + 2] = given::<$type, { third(CALL, $kind) }> as *const c_void;
        all[CALL_NONVIRTUAL + $kind * 3] = $exact as *const c_void;
        all[CALL_NONVIRTUAL + $kind * 3 + 1] = listed_of::<$type, { third(CALL_NONVIRTUAL, $kind) }> as *const c_void;
        all[CALL_NONVIRTUAL + $kind * 3 + 2] = given_of::<$type, { third(CALL_NONVIRTUAL, $kind) }> as *const c_void;
        all[CALL_STATIC + $kind * 3] = $fixed as *const c_void;
        all[CALL_STATIC + $kind * 3 + 1] = listed::<$type, { third(CALL_STATIC, $kind) }> as *const c_void;
        all[CALL_STATIC + $kind * 3 + 2] = given::<$type, { third(CALL_STATIC, $kind) }> as *const c_void;
    )* }; }
    calls! {
        0 u64: ddb_call_l ddb_exact_l ddb_static_l; 1 u64: ddb_call_z ddb_exact_z ddb_static_z; 2 u64: ddb_call_b ddb_exact_b ddb_static_b;
        3 u64: ddb_call_c ddb_exact_c ddb_static_c; 4 u64: ddb_call_s ddb_exact_s ddb_static_s; 5 u64: ddb_call_i ddb_exact_i ddb_static_i;
        6 u64: ddb_call_j ddb_exact_j ddb_static_j; 7 f32: ddb_call_f ddb_exact_f ddb_static_f; 8 f64: ddb_call_d ddb_exact_d ddb_static_d;
        9 u64: ddb_call_v ddb_exact_v ddb_static_v;
    }
    macro_rules! fields { ($($kind:literal $type:ty;)*) => { $(
        all[GET + $kind] = get_field::<$type, { GET + $kind }> as *const c_void;
        all[SET + $kind] = set_field::<$type, { SET + $kind }> as *const c_void;
        all[GET_STATIC + $kind] = get_field::<$type, { GET_STATIC + $kind }> as *const c_void;
        all[SET_STATIC + $kind] = set_field::<$type, { SET_STATIC + $kind }> as *const c_void;
    )* }; }
    fields! { 0 u64; 1 u64; 2 u64; 3 u64; 4 u64; 5 u64; 6 u64; 7 f32; 8 f64; }
    macro_rules! arrays { ($($kind:literal)*) => { $(
        all[ARRAY_ELEMENTS + $kind - 1] = array_elements::<$kind> as *const c_void;
        all[RELEASE_ARRAY_ELEMENTS + $kind - 1] = release_array as *const c_void;
        all[GET_REGION + $kind - 1] = get_region::<$kind> as *const c_void;
        all[SET_REGION + $kind - 1] = set_region::<$kind> as *const c_void;
    )* }; }
    arrays!(1 2 3 4 5 6 7 8);
    all[DEFINE_CLASS] = define_class as *const c_void;
    all[FIND_CLASS] = find_class as *const c_void;
    all[FROM_REFLECTED_METHOD] = from_reflected_method as *const c_void;
    all[THROW_NEW] = throw_new as *const c_void;
    all[FATAL_ERROR] = fatal_error as *const c_void;
    all[NEW_OBJECT] = ddb_new_object as *const c_void;
    all[NEW_OBJECT + 1] = listed::<u64, { NEW_OBJECT + 2 }> as *const c_void;
    all[NEW_OBJECT + 2] = given::<u64, { NEW_OBJECT + 2 }> as *const c_void;
    all[GET_METHOD] = member::<GET_METHOD> as *const c_void;
    all[GET_FIELD] = member::<GET_FIELD> as *const c_void;
    all[GET_STATIC_METHOD] = member::<GET_STATIC_METHOD> as *const c_void;
    all[GET_STATIC_FIELD] = member::<GET_STATIC_FIELD> as *const c_void;
    all[NEW_STRING] = new_string as *const c_void;
    all[STRING_CHARS] = string_chars as *const c_void;
    all[RELEASE_STRING_CHARS] = release_string as *const c_void;
    all[NEW_STRING_UTF] = new_string_utf as *const c_void;
    all[STRING_UTF_LENGTH] = string_utf_length as *const c_void;
    all[STRING_UTF_CHARS] = string_utf_chars as *const c_void;
    all[RELEASE_STRING_UTF_CHARS] = release_string as *const c_void;
    all[REGISTER_NATIVES] = register_natives as *const c_void;
    all[GET_VM] = get_vm as *const c_void;
    all[STRING_REGION] = string_region as *const c_void;
    all[STRING_UTF_REGION] = string_utf_region as *const c_void;
    all[ARRAY_CRITICAL] = array_critical as *const c_void;
    all[RELEASE_ARRAY_CRITICAL] = release_array as *const c_void;
    all[STRING_CRITICAL] = string_chars as *const c_void;
    all[RELEASE_STRING_CRITICAL] = release_string as *const c_void;
    all[NEW_BUFFER] = new_buffer as *const c_void;
    all[BUFFER_ADDRESS] = buffer_address as *const c_void;
    // Four are kept free, and a missing one would only show when an app needs it.
    let mut i = GET_VERSION;
    while i < FUNCTIONS { assert!(!all[i].is_null()); i += 1; }
    all
});
