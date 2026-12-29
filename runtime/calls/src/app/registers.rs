//! Calls between C and functions whose arguments are only known while the app runs.
use super::{env, give_up, shared};
use crate::link::{Channel, Side, PAYLOAD};
use core::{arch::global_asm, ptr, slice};

/// The most arguments that a method has: 255, the environment and the object.
const MOST: usize = 257;
#[cfg(target_arch = "aarch64")]
const NUMBERS: usize = 8;
#[cfg(target_arch = "x86_64")]
const NUMBERS: usize = 6;
const FRACTIONS: usize = 8;

extern "C" {
    /// Calls the function with these registers and stack. Puts both kinds of result in the last place.
    fn ddb_invoke(function: usize, numbers: *const u64, fractions: *const u64, stack: *const u64, count: usize, results: *mut u64);
}
#[cfg(target_arch = "aarch64")]
global_asm!(
    ".globl ddb_invoke", ".hidden ddb_invoke", ".type ddb_invoke, %function", "ddb_invoke:",
    "hint #34",
    "stp x29, x30, [sp, #-32]!", "mov x29, sp", "str x5, [sp, #16]",
    "mov x9, x0", "mov x10, x1",
    "ldp d0, d1, [x2]", "ldp d2, d3, [x2, #16]", "ldp d4, d5, [x2, #32]", "ldp d6, d7, [x2, #48]",
    // The stack stays a multiple of 16.
    "add x11, x4, #1", "and x11, x11, #-2", "sub sp, sp, x11, lsl #3",
    "mov x12, sp",
    "2: cbz x4, 3f", "ldr x13, [x3], #8", "str x13, [x12], #8", "sub x4, x4, #1", "b 2b",
    "3: ldp x0, x1, [x10]", "ldp x2, x3, [x10, #16]", "ldp x4, x5, [x10, #32]", "ldp x6, x7, [x10, #48]",
    "blr x9",
    "mov sp, x29", "ldr x9, [sp, #16]", "str x0, [x9]", "str d0, [x9, #8]",
    "ldp x29, x30, [sp], #32", "ret",
    ".size ddb_invoke, . - ddb_invoke",
);
#[cfg(target_arch = "x86_64")]
global_asm!(
    ".globl ddb_invoke", ".hidden ddb_invoke", ".type ddb_invoke, @function", "ddb_invoke:",
    "push rbp", "mov rbp, rsp", "push r9", "push r9",
    "mov r11, rdi", "mov r10, rsi",
    "movsd xmm0, [rdx]", "movsd xmm1, [rdx + 8]", "movsd xmm2, [rdx + 16]", "movsd xmm3, [rdx + 24]",
    "movsd xmm4, [rdx + 32]", "movsd xmm5, [rdx + 40]", "movsd xmm6, [rdx + 48]", "movsd xmm7, [rdx + 56]",
    "lea rax, [r8 + 1]", "and rax, -2", "shl rax, 3", "sub rsp, rax",
    "2: test r8, r8", "jz 3f", "mov rax, [rcx + r8 * 8 - 8]", "mov [rsp + r8 * 8 - 8], rax", "dec r8", "jmp 2b",
    "3: mov rdi, [r10]", "mov rsi, [r10 + 8]", "mov rdx, [r10 + 16]", "mov rcx, [r10 + 24]", "mov r8, [r10 + 32]", "mov r9, [r10 + 40]",
    "mov eax, 8", "call r11",
    "mov r9, [rbp - 8]", "mov [r9], rax", "movsd [r9 + 8], xmm0",
    "leave", "ret",
    ".size ddb_invoke, . - ddb_invoke",
);

/// Call a function of the app for Java, and answer with what it gave.
///
/// # Safety
/// The function takes a JNI environment, unless it is one of C, and then what the message has. It
/// gives this kind.
pub unsafe fn call(channel: &Channel, function: usize, result: u8, count: usize, of_c: bool) {
    let given = channel.payload();
    let (values, kinds) = given.split_at((count * 8).min(given.len()));
    if count >= MOST || kinds.len() != count { give_up(format_args!("DDB a call of Java is wrong")); }
    let (mut numbers, mut fractions, mut stack) = ([0; 8], [0; FRACTIONS], [0; MOST]);
    if !of_c { numbers[0] = env::pointer().addr() as u64; }
    let (mut number, mut fraction, mut left) = (usize::from(!of_c), 0, 0);
    for (value, kind) in values.chunks_exact(8).zip(kinds) {
        let mut bits = [0; 8];
        bits.copy_from_slice(value);
        let mut value = u64::from_ne_bytes(bits);
        if *kind == b'P' { value += shared::arena() as u64; }
        match kind {
            b'F' | b'D' if fraction < FRACTIONS => { fractions[fraction] = value; fraction += 1; }
            b'F' | b'D' => { stack[left] = value; left += 1; }
            _ if number < NUMBERS => { numbers[number] = value; number += 1; }
            _ => { stack[left] = value; left += 1; }
        }
    }
    let mut results = [0; 2];
    // SAFETY: The caller promises that the function takes this. The arrays have as much as is read.
    unsafe { ddb_invoke(function, numbers.as_ptr(), fractions.as_ptr(), stack.as_ptr(), left, results.as_mut_ptr()); }
    // Of a function of C, it is text. Java's functions have it for a short number.
    if of_c && result == b'S' {
        // SAFETY: The caller promises that it gives text.
        let text = unsafe { super::bytes(ptr::with_exposed_provenance(results[0] as usize)) };
        return channel.answer(Side::Guest, [u64::from(results[0] != 0), 0], &[&text[..text.len().min(PAYLOAD)]]);
    }
    channel.answer(Side::Guest, [results[usize::from(matches!(result, b'F' | b'D'))], 0], &[]);
}

/// Where a function finds its arguments after `...`: the `va_list` of C.
#[cfg(target_arch = "aarch64")]
#[repr(C)]
pub struct List { stack: *const u64, numbers_end: *const u8, fractions_end: *const u8, numbers: i32, fractions: i32 }
#[cfg(target_arch = "aarch64")]
impl List {
    unsafe fn next(&mut self, fraction: bool) -> u64 {
        let (left, end, size) = if fraction { (&mut self.fractions, self.fractions_end, 16) } else { (&mut self.numbers, self.numbers_end, 8) };
        if *left < 0 {
            // SAFETY: That many bytes before the end are still unread.
            let value = unsafe { end.offset(*left as isize).cast::<u64>().read() };
            *left += size;
            return value;
        }
        // SAFETY: The caller promises that there is another one.
        unsafe { let value = self.stack.read(); self.stack = self.stack.add(1); value }
    }
}
#[cfg(target_arch = "x86_64")]
#[repr(C)]
pub struct List { numbers: u32, fractions: u32, stack: *const u64, saved: *const u8 }
#[cfg(target_arch = "x86_64")]
impl List {
    unsafe fn next(&mut self, fraction: bool) -> u64 {
        let (at, end, size) = if fraction { (&mut self.fractions, 176, 16) } else { (&mut self.numbers, 48, 8) };
        if *at < end {
            // SAFETY: This is within what was saved.
            let value = unsafe { self.saved.add(*at as usize).cast::<u64>().read() };
            *at += size;
            return value;
        }
        // SAFETY: The caller promises that there is another one.
        unsafe { let value = self.stack.read(); self.stack = self.stack.add(1); value }
    }
}

/// The arguments of a method, as `jvalue`s.
pub struct Values { all: [u64; MOST], count: usize }
impl Values {
    /// # Safety
    /// The list has arguments of these kinds.
    pub unsafe fn listed(kinds: &[u8], list: &mut List) -> Self {
        // SAFETY: The caller promises this.
        Self::with(kinds, |kind| unsafe {
            match kind {
                // C turns these into the larger type.
                b'F' => (f64::from_bits(list.next(true)) as f32).to_bits().into(),
                b'D' => list.next(true),
                _ => list.next(false),
            }
        })
    }
    /// # Safety
    /// There are as many `jvalue`s as kinds.
    pub unsafe fn given(kinds: &[u8], values: *const u64) -> Self {
        let mut at = 0;
        // SAFETY: The caller promises this.
        Self::with(kinds, |_| unsafe { at += 1; values.add(at - 1).read() })
    }
    fn with(kinds: &[u8], mut next: impl FnMut(u8) -> u64) -> Self {
        let mut all = [0; MOST];
        for (to, &kind) in all.iter_mut().zip(kinds) { *to = next(kind); }
        Self { all, count: kinds.len() }
    }
    pub fn bytes(&self) -> &[u8] {
        // SAFETY: Numbers can be read as bytes.
        unsafe { slice::from_raw_parts(self.all.as_ptr().cast(), self.count * 8) }
    }
}

/// Defines functions with `...`. Each saves the registers that can have arguments, and calls the
/// one that takes a list. `$named` is how many arguments come before the dots.
macro_rules! variadic {
    ($named:literal $register64:literal $registerarm:literal: $($name:ident => $target:expr;)*) => { $(
        #[cfg(target_arch = "aarch64")]
        core::arch::global_asm!(
            concat!(".globl ", stringify!($name)), concat!(".hidden ", stringify!($name)), concat!(".type ", stringify!($name), ", %function"), concat!(stringify!($name), ":"),
            "hint #34",
            "stp x29, x30, [sp, #-256]!", "mov x29, sp",
            "stp x0, x1, [sp, #16]", "stp x2, x3, [sp, #32]", "stp x4, x5, [sp, #48]", "stp x6, x7, [sp, #64]",
            "stp q0, q1, [sp, #80]", "stp q2, q3, [sp, #112]", "stp q4, q5, [sp, #144]", "stp q6, q7, [sp, #176]",
            "add x9, sp, #256", "add x10, sp, #80", "stp x9, x10, [sp, #208]",
            "add x9, sp, #208", "str x9, [sp, #224]",
            "mov w9, #-{left}", "mov w10, #-128", "stp w9, w10, [sp, #232]",
            concat!("add ", $registerarm, ", sp, #208"),
            "bl {target}",
            "ldp x29, x30, [sp], #256", "ret",
            left = const (8 - $named) * 8, target = sym $target,
        );
        #[cfg(target_arch = "x86_64")]
        core::arch::global_asm!(
            concat!(".globl ", stringify!($name)), concat!(".hidden ", stringify!($name)), concat!(".type ", stringify!($name), ", @function"), concat!(stringify!($name), ":"),
            "sub rsp, 216",
            "mov [rsp], rdi", "mov [rsp + 8], rsi", "mov [rsp + 16], rdx", "mov [rsp + 24], rcx", "mov [rsp + 32], r8", "mov [rsp + 40], r9",
            "movaps [rsp + 48], xmm0", "movaps [rsp + 64], xmm1", "movaps [rsp + 80], xmm2", "movaps [rsp + 96], xmm3",
            "movaps [rsp + 112], xmm4", "movaps [rsp + 128], xmm5", "movaps [rsp + 144], xmm6", "movaps [rsp + 160], xmm7",
            "mov dword ptr [rsp + 176], {read}", "mov dword ptr [rsp + 180], 48",
            "lea rax, [rsp + 224]", "mov [rsp + 184], rax", "mov [rsp + 192], rsp",
            concat!("lea ", $register64, ", [rsp + 176]"),
            "call {target}",
            "add rsp, 216", "ret",
            read = const $named * 8, target = sym $target,
        );
        extern "C" { fn $name(); }
    )* };
}
pub(super) use variadic;
