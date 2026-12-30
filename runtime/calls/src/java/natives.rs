//! Functions for Java's native methods. Java needs a real one for each, so there is a row of them
//! that only differ in where they are; that says which method it is.
use super::{ask_app_in_place, give_up, mine, shared, jni::{address, Env, Object}};
use crate::link::{ask, jni::REGISTER_NATIVES, shape};
use std::{arch::global_asm, collections::HashMap, ffi::CString, ptr, slice, sync::{Mutex, OnceLock}};

const MOST: usize = 8192;
struct Native {
    function: u64, kinds: Vec<u8>, result: u8,
    /// The engine's one that makes a frame. A patch is called before.
    frame: bool,
}
/// Unity's name and type for that.
const FRAME: (&[u8], &[u8]) = (b"nativeRender", b"()Z");
static ALL: [OnceLock<Native>; MOST] = [const { OnceLock::new() }; MOST];
/// Those that have a place already, by the app's function and the type.
type Known = HashMap<(u64, Vec<u8>), usize>;
static KNOWN: Mutex<Option<Known>> = Mutex::new(None);

extern "C" { static ddb_row: [[u8; 16]; MOST]; }
global_asm!(
    ".p2align 4", ".globl ddb_row", ".hidden ddb_row", "ddb_row:",
    ".rept {most}", "call 2f", ".p2align 4", ".endr",
    // Here the stack has: where in the row it was called, where Java goes on, and the arguments
    // for which there were no registers.
    "2: push rbp", "mov rbp, rsp", "sub rsp, 120",
    "mov [rsp], rdi", "mov [rsp + 8], rsi", "mov [rsp + 16], rdx", "mov [rsp + 24], rcx", "mov [rsp + 32], r8", "mov [rsp + 40], r9",
    "movsd [rsp + 48], xmm0", "movsd [rsp + 56], xmm1", "movsd [rsp + 64], xmm2", "movsd [rsp + 72], xmm3",
    "movsd [rsp + 80], xmm4", "movsd [rsp + 88], xmm5", "movsd [rsp + 96], xmm6", "movsd [rsp + 104], xmm7",
    "mov rdi, [rbp + 8]", "lea rsi, [rip + ddb_row]", "sub rdi, rsi", "shr rdi, 4",
    "mov rsi, rsp", "lea rdx, [rbp + 24]",
    "call {called}",
    "movq xmm0, rax", "leave", "add rsp, 8", "ret",
    most = const MOST, called = sym called,
);

/// Java called the function with this number.
///
/// # Safety
/// `saved` has the registers, six for numbers and eight for fractions, and `stack` the rest.
unsafe extern "C" fn called(number: usize, saved: *const u64, mut stack: *const u64) -> u64 {
    let Some(native) = ALL[number].get() else { give_up("Java calls a method that is not there") };
    // SAFETY: The caller promises this.
    let (numbers, fractions) = unsafe { (slice::from_raw_parts(saved, 6), slice::from_raw_parts(saved.add(6), 8)) };
    // The first is the environment, and the second the object or class.
    let env = Env::from_address(numbers[0]);
    if native.frame { env.call_plain(shared().class, shared().frame); }
    let (mut numbers, mut fractions) = (numbers[1..].iter(), fractions.iter());
    // Java's threads have little room, and such calls can be within each other. So the arguments go
    // to the channel directly.
    let channel = mine();
    let count = native.kinds.len();
    let (values, rest) = channel.space().split_at_mut(count * 8);
    for (to, kind) in values.chunks_exact_mut(8).zip(&native.kinds) {
        let register = if matches!(kind, b'F' | b'D') { fractions.next() } else { numbers.next() };
        let value = register.copied().unwrap_or_else(|| {
            // SAFETY: Java put it there, as the method takes one more.
            unsafe { stack = stack.add(1); stack.sub(1).read() }
        });
        to.copy_from_slice(&value.to_ne_bytes());
    }
    rest[..count].copy_from_slice(&native.kinds);
    ask_app_in_place(env, channel, ask::CALL, &[native.function, native.result.into(), count as u64], count * 9)[0]
}

/// Let a method of a class call a function of the app. If the class has no such method, that is an
/// exception of Java.
pub fn bind(env: Env, class: Object, name: &[u8], signature: &[u8], function: u64) -> bool {
    // Android once had `!` for faster ones.
    let signature = signature.strip_prefix(b"!").unwrap_or(signature);
    let mut kinds = vec![b'L'];
    if shape(signature, |kind| kinds.push(kind)).is_none() { return false; }
    let result = kinds.pop().unwrap_or(b'V');
    let number = {
        let Ok(mut known) = KNOWN.lock() else { return false; };
        let known = known.get_or_insert_with(HashMap::new);
        let next = known.len();
        *known.entry((function, signature.to_vec())).or_insert(next)
    };
    let Some(place) = ALL.get(number) else { give_up("the app has too many native methods") };
    place.get_or_init(|| Native { function, kinds, result, frame: (name, signature) == FRAME });

    let (Ok(name), Ok(signature)) = (CString::new(name), CString::new(signature)) else { return false; };
    // SAFETY: This only takes the address.
    let start = unsafe { ptr::addr_of!(ddb_row[number]) }.expose_provenance() as u64;
    let method = [address(&name), address(&signature), start];
    // SAFETY: It takes a class, and one method as JNI describes them.
    unsafe { env.plain(REGISTER_NATIVES, [class.0, method.as_ptr().expose_provenance() as u64, 1, 0]) as i32 == 0 }
}
