//! What both sides share: a file in memory with a channel for each thread that has
//! something to do with both.
//!
//! A channel belongs to one thread of each side, and only one of the two runs at a time.
//! It sends the other a request and waits. The other one answers, or first asks something
//! itself: a method of Java calls the app, which calls Java, and so on.
use core::{cell::UnsafeCell, ffi::{c_int, c_long}, hint::spin_loop, ptr, slice, sync::atomic::{AtomicU32, Ordering}};

/// The number of the file, in both programs.
pub const FILE: c_int = 5;
pub const CHANNELS: usize = 256;
/// The most that goes along with a message.
pub const PAYLOAD: usize = 64 * 1024 - 128;
/// Memory of the app is in the file at its own address, so the rest comes after all of these.
pub const CHANNELS_AT: u64 = 1 << 48;
/// Memory that Java makes for both.
pub const ARENA_AT: u64 = CHANNELS_AT + (1 << 32);
pub const ARENA: usize = 1 << 30;
pub const PAGE: u64 = 4096;

/// For new threads: Java's side asks on the first, the app's on the second.
pub const HOST_ASKS: usize = 0;
pub const GUEST_ASKS: usize = 1;
/// The main threads.
pub const MAIN: usize = 2;
const FIRST: usize = 3;

#[derive(Clone, Copy, PartialEq)]
#[repr(u32)]
pub enum Side { Host = 1, Guest = 2 }

/// What the thread that has a channel is asked.
pub mod ask {
    /// The thread ends. This has no answer.
    pub const END: u32 = 0;

    // To the app's side
    /// Start a thread for this channel.
    pub const START: u32 = 1;
    /// Load a library. The answer is 0 and what JNI_OnLoad gave, or 1 and why not.
    pub const LOAD: u32 = 2;
    /// The address of the first of these symbols that a library has, or 0.
    pub const FIND: u32 = 3;
    /// Call this address. The kinds of the arguments follow the arguments.
    pub const CALL: u32 = 4;
    /// Call a function that knows nothing of JNI. In addition, `P` is a place in the memory that
    /// Java makes for both. The result `S` is text, which comes with the answer, whose first number
    /// says if there is any.
    pub const CALL_C: u32 = 5;

    // To Java's side
    /// Attach a new thread of Java to this channel.
    pub const ATTACH: u32 = 10;
    /// Call this function of JNI with up to four numbers.
    pub const PLAIN: u32 = 11;
    /// This is only the first part of what goes along with the next request.
    pub const MORE: u32 = 12;
    pub const FIND_CLASS: u32 = 13;
    /// The method or field with this name and type.
    pub const MEMBER: u32 = 14;
    /// A method from its object, with its type.
    pub const REFLECTED: u32 = 15;
    pub const METHOD: u32 = 16;
    pub const GET_FIELD: u32 = 17;
    pub const SET_FIELD: u32 = 18;
    pub const THROW: u32 = 19;
    pub const NEW_STRING: u32 = 20;
    pub const NEW_STRING_UTF: u32 = 21;
    pub const STRING_PART: u32 = 22;
    pub const STRING_PART_UTF: u32 = 23;
    pub const ARRAY_GET: u32 = 24;
    pub const ARRAY_SET: u32 = 25;
    pub const REGISTER: u32 = 26;
    pub const BUFFER_NEW: u32 = 27;
    /// Where a buffer is: `at::NOWHERE`, or one of the others and a place in it.
    pub const BUFFER_ADDRESS: u32 = 28;
    /// Which of `jni::TYPES` an array has.
    pub const ARRAY_KIND: u32 = 29;
}

/// Where a buffer of Java can be.
pub mod at {
    pub const NOWHERE: u64 = 0;
    /// In the memory that Java makes for both. The place counts from its start.
    pub const ARENA: u64 = 1;
    /// In the app's own memory, at this address there.
    pub const APP: u64 = 2;
}

const REQUEST: u32 = 1;
const ANSWER: u32 = 2;

extern "C" { fn syscall(number: c_long, ...) -> c_long; }
#[cfg(target_arch = "x86_64")]
const FUTEX: c_long = 202;
#[cfg(target_arch = "aarch64")]
const FUTEX: c_long = 98;
const FUTEX_WAIT: c_int = 0;
const FUTEX_WAKE: c_int = 1;
/// The other side mostly answers within microseconds, and sleeping takes longer than that.
const SPINS: u32 = 4000;

#[repr(C)]
struct Contents { kind: u32, what: u32, numbers: [u64; 6], size: u32, _even: u32, payload: [u8; PAYLOAD] }
#[repr(C, align(64))]
pub struct Channel {
    /// Whose turn it is.
    turn: AtomicU32,
    /// Whether each side sleeps until its turn.
    sleeps: [AtomicU32; 2],
    taken: AtomicU32,
    contents: UnsafeCell<Contents>,
}
// SAFETY: Only the side whose turn it is touches the contents, and it is one thread.
unsafe impl Sync for Channel {}

#[derive(Clone, Copy)]
pub struct Message { pub what: u32, pub numbers: [u64; 6] }

impl Channel {
    /// Take a free one, on which it is this side's turn.
    pub fn take(all: &[Channel], turn: Side) -> Option<usize> {
        let found = (FIRST..CHANNELS).find(|&i| all[i].taken.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Relaxed).is_ok())?;
        all[found].turn.store(turn as u32, Ordering::Release);
        Some(found)
    }
    pub fn give_back(&self) { self.taken.store(0, Ordering::Release); }

    /// Contents that belong to this side now.
    fn contents(&self) -> *mut Contents { self.contents.get() }
    /// What came along with the last message. It is gone when the next one is sent.
    pub fn payload(&self) -> &[u8] {
        // SAFETY: It is this side's turn, so nobody writes. The size is within the array.
        unsafe {
            let size = ((*self.contents()).size as usize).min(PAYLOAD);
            slice::from_raw_parts(ptr::addr_of!((*self.contents()).payload).cast(), size)
        }
    }
    /// The whole space, to put an answer together in place.
    #[allow(clippy::mut_from_ref)] // The caller has the turn, and sends right after this.
    pub fn space(&self) -> &mut [u8] {
        // SAFETY: As above.
        unsafe { slice::from_raw_parts_mut(ptr::addr_of_mut!((*self.contents()).payload).cast(), PAYLOAD) }
    }

    fn send(&self, me: Side, kind: u32, message: Message, size: usize) {
        // SAFETY: It is this side's turn.
        unsafe {
            let contents = self.contents();
            (*contents).kind = kind;
            (*contents).what = message.what;
            (*contents).numbers = message.numbers;
            (*contents).size = size as u32;
        }
        let other = if me == Side::Host { Side::Guest } else { Side::Host };
        self.turn.store(other as u32, Ordering::SeqCst);
        // SAFETY: The address is that of a number of this size.
        if self.sleeps[other as usize - 1].swap(0, Ordering::SeqCst) != 0 { unsafe { syscall(FUTEX, self.turn.as_ptr(), FUTEX_WAKE, 1); } }
    }
    fn wait(&self, me: Side) {
        for _ in 0..SPINS {
            if self.turn.load(Ordering::Acquire) == me as u32 { return; }
            spin_loop();
        }
        let sleeps = &self.sleeps[me as usize - 1];
        loop {
            sleeps.store(1, Ordering::SeqCst);
            let turn = self.turn.load(Ordering::SeqCst);
            if turn == me as u32 { break; }
            // SAFETY: As above. It returns at once if the number is another one by now.
            unsafe { syscall(FUTEX, self.turn.as_ptr(), FUTEX_WAIT, turn, 0usize); }
        }
        sleeps.store(0, Ordering::SeqCst);
    }
    fn received(&self) -> (u32, Message) {
        // SAFETY: It is this side's turn.
        unsafe { ((*self.contents()).kind, Message { what: (*self.contents()).what, numbers: (*self.contents()).numbers }) }
    }

    /// Copy these to `space`. Returns how much that is.
    pub fn put(&self, parts: &[&[u8]]) -> usize {
        let space = self.space();
        let mut at = 0;
        for part in parts {
            space[at..at + part.len()].copy_from_slice(part);
            at += part.len();
        }
        at
    }
    /// Ask the other side, and do what it asks meanwhile. Returns two numbers.
    pub fn ask(&self, me: Side, what: u32, numbers: &[u64], parts: &[&[u8]], serve: &mut dyn FnMut(&Self, Message)) -> [u64; 2] {
        let size = self.put(parts);
        self.ask_in_place(me, what, numbers, size, serve)
    }
    /// As above, with that much in `space` already.
    pub fn ask_in_place(&self, me: Side, what: u32, numbers: &[u64], size: usize, serve: &mut dyn FnMut(&Self, Message)) -> [u64; 2] {
        let mut all = [0; 6];
        all[..numbers.len()].copy_from_slice(numbers);
        self.send(me, REQUEST, Message { what, numbers: all }, size);
        loop {
            self.wait(me);
            match self.received() {
                (ANSWER, message) => return [message.numbers[0], message.numbers[1]],
                (_, message) => serve(self, message),
            }
        }
    }
    /// Tell the other side that this one is gone.
    pub fn end(&self, me: Side) { self.send(me, REQUEST, Message { what: ask::END, numbers: [0; 6] }, 0); }
    pub fn answer(&self, me: Side, numbers: [u64; 2], parts: &[&[u8]]) {
        let size = self.put(parts);
        self.answer_in_place(me, numbers, size);
    }
    /// The answer is in `space` already.
    pub fn answer_in_place(&self, me: Side, numbers: [u64; 2], size: usize) {
        self.send(me, ANSWER, Message { what: 0, numbers: [numbers[0], numbers[1], 0, 0, 0, 0] }, size);
    }
    /// Do what the other side asks, until it ends.
    pub fn serve(&self, me: Side, serve: &mut dyn FnMut(&Self, Message)) {
        loop {
            self.wait(me);
            let (_, message) = self.received();
            if message.what == ask::END { return; }
            serve(self, message);
        }
    }
}

/// The kind of each argument of a method, as one letter, and then that of the result.
pub fn shape(signature: &[u8], mut each: impl FnMut(u8)) -> Option<()> {
    let mut at = 1;
    if signature.first() != Some(&b'(') { return None; }
    loop {
        let result = *signature.get(at)? == b')';
        at += usize::from(result);
        let start = at;
        while *signature.get(at)? == b'[' { at += 1; }
        let letter = signature[at];
        match letter {
            b'L' => at += signature[at..].iter().position(|&b| b == b';')?,
            b'Z' | b'B' | b'C' | b'S' | b'I' | b'J' | b'F' | b'D' => (),
            b'V' if result && at == start => (),
            _ => return None,
        }
        at += 1;
        each(if letter == b'L' || at - start > 1 { b'L' } else { letter });
        if result { return (at == signature.len()).then_some(()); }
    }
}

/// The functions of JNI by number. Those that differ only in the type that they are for
/// follow each other, in the order of `TYPES`; calls have three for each type.
pub mod jni {
    pub const FUNCTIONS: usize = 233;
    pub const TYPES: &[u8; 10] = b"LZBCSIJFDV";
    pub const SIZES: [usize; 8] = [1, 1, 2, 2, 4, 8, 4, 8];
    pub const GET_VERSION: usize = 4;
    pub const DEFINE_CLASS: usize = 5;
    pub const FIND_CLASS: usize = 6;
    pub const FROM_REFLECTED_METHOD: usize = 7;
    pub const THROW_NEW: usize = 14;
    pub const FATAL_ERROR: usize = 18;
    pub const NEW_OBJECT: usize = 28;
    pub const GET_METHOD: usize = 33;
    pub const CALL: usize = 34;
    pub const CALL_NONVIRTUAL: usize = 64;
    pub const GET_FIELD: usize = 94;
    pub const GET: usize = 95;
    pub const SET: usize = 104;
    pub const GET_STATIC_METHOD: usize = 113;
    pub const CALL_STATIC: usize = 114;
    pub const GET_STATIC_FIELD: usize = 144;
    pub const GET_STATIC: usize = 145;
    pub const SET_STATIC: usize = 154;
    pub const NEW_STRING: usize = 163;
    pub const STRING_LENGTH: usize = 164;
    pub const STRING_CHARS: usize = 165;
    pub const RELEASE_STRING_CHARS: usize = 166;
    pub const NEW_STRING_UTF: usize = 167;
    pub const STRING_UTF_LENGTH: usize = 168;
    pub const STRING_UTF_CHARS: usize = 169;
    pub const RELEASE_STRING_UTF_CHARS: usize = 170;
    pub const ARRAY_LENGTH: usize = 171;
    /// From here on, `TYPES` without the object.
    pub const ARRAY_ELEMENTS: usize = 183;
    pub const RELEASE_ARRAY_ELEMENTS: usize = 191;
    pub const GET_REGION: usize = 199;
    pub const SET_REGION: usize = 207;
    pub const REGISTER_NATIVES: usize = 215;
    pub const GET_VM: usize = 219;
    pub const STRING_REGION: usize = 220;
    pub const STRING_UTF_REGION: usize = 221;
    pub const ARRAY_CRITICAL: usize = 222;
    pub const RELEASE_ARRAY_CRITICAL: usize = 223;
    pub const STRING_CRITICAL: usize = 224;
    pub const RELEASE_STRING_CRITICAL: usize = 225;
    pub const NEW_BUFFER: usize = 229;
    pub const BUFFER_ADDRESS: usize = 230;
}

const _: () = assert!(size_of::<Channel>() == 64 * 1024 && PAYLOAD % 8 == 0);
