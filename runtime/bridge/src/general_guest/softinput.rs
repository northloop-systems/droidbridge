//! Unity's soft keyboard. A phone shows an edit field above the game and reports
//! its text; here the viewer's keyboard edits that text directly, at its end.
use super::{clipboard, equals, literal, patch, play::Args, pool, tag, Env, Handle};
use core::{ffi::{c_char, c_void}, ptr, sync::atomic::{AtomicPtr, Ordering}};
use ddb_system::Mutex;

const LONGEST: usize = 1024;
const ENTER: i32 = 66;
const KEYPAD_ENTER: i32 = 160;
const BACKSPACE: i32 = 67;
const ESCAPE: i32 = 111;
// With Ctrl. There is no selection, so copying takes the whole text.
const COPY: i32 = 31;
const CUT: i32 = 52;
const PASTE: i32 = 50;
const CTRL: u32 = 0x1000;

#[derive(Clone, Copy, PartialEq)]
enum Do { Show, Hide, SetText, Ignore }
/// Methods libunity calls on UnityPlayer to control the field.
static METHODS: &[(&[u8], &[u8], Do)] = &[
    (b"showSoftInput\0", b"(Ljava/lang/String;IZZZZLjava/lang/String;IZZ)V\0", Do::Show),
    (b"hideSoftInput\0", b"()V\0", Do::Hide),
    (b"setSoftInputStr\0", b"(Ljava/lang/String;)V\0", Do::SetText),
    (b"setHideInputField\0", b"(Z)V\0", Do::Ignore),
    (b"setSelection\0", b"(II)V\0", Do::Ignore),
    (b"setCharacterLimit\0", b"(I)V\0", Do::Ignore),
];

#[derive(Clone, Copy, PartialEq)]
enum End { No, Done, Canceled }
struct Field { open: bool, multiline: bool, /** A password. */ secret: bool, limit: usize, text: [u16; LONGEST], len: usize, changed: bool, shown: bool, enter: u8, end: End }
static FIELD: Mutex<Field> = Mutex::new(Field { open: false, multiline: false, secret: false, limit: LONGEST, text: [0; LONGEST], len: 0,
    changed: false, shown: false, enter: 0, end: End::No });

/// Natives of UnityPlayer that report the field to the game.
#[derive(Clone, Copy)]
enum Tell { Text, Selection, Visible, Closed, Canceled }
static NATIVES: &[(&[u8], &[u8])] = &[
    (b"nativeSetInputString\0", b"(Ljava/lang/String;)V\0"),
    (b"nativeSetInputSelection\0", b"(II)V\0"),
    (b"nativeSetKeyboardIsVisible\0", b"(Z)V\0"),
    (b"nativeSoftInputClosed\0", b"()V\0"),
    (b"nativeSoftInputCanceled\0", b"()V\0"),
];
static FUNCTIONS: [AtomicPtr<c_void>; 5] = [const { AtomicPtr::new(ptr::null_mut()) }; 5];
pub(super) unsafe fn capture(name: *const c_char, sig: *const c_char, function: Handle) {
    if let Some(i) = NATIVES.iter().position(|n| equals(name, n.0) && equals(sig, n.1)) { FUNCTIONS[i].store(function, Ordering::Relaxed); }
}
/// Call a native, which may use the field. Unused integer arguments are ignored
/// by the callee.
unsafe fn tell(env: *mut Env, what: Tell, a: usize, b: usize) {
    let function = FUNCTIONS[what as usize].load(Ordering::Relaxed);
    if function.is_null() { return; }
    core::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, usize, usize)>(function)(env, tag(3), a, b);
}

pub(super) unsafe fn method(name: *const c_char, sig: *const c_char) -> Option<Handle> {
    METHODS.iter().find(|m| equals(name, m.0) && equals(sig, m.1)).map(|m| ptr::from_ref(m) as Handle)
}
unsafe fn load(f: &mut Field, text: Handle) {
    f.len = 0;
    if text.is_null() || !literal(text) { return; }
    let Some((units, count)) = pool::units(text) else { return; };
    f.len = count.min(LONGEST);
    f.text[..f.len].copy_from_slice(&units[..f.len]);
}
/// Answer a void call, or report that the method is not one of these.
pub(super) unsafe fn call(method: Handle, args: Handle) -> bool {
    let Some(what) = METHODS.iter().find(|m| ptr::from_ref(*m) as Handle == method).map(|m| m.2) else { return false; };
    let f = &mut *FIELD.lock();
    match what {
        Do::Show => {
            load(f, Args::List(args).get(0) as Handle);
            f.multiline = Args::List(args).get(3) as u8 != 0;
            f.secret = Args::List(args).get(4) as u8 != 0;
            let limit = Args::List(args).get(7) as i32;
            f.limit = if limit > 0 { (limit as usize).min(LONGEST) } else { LONGEST };
            f.end = End::No;
            f.enter = 0;
            f.changed = true;
            f.open = true;
        }
        Do::Hide => f.open = false,
        Do::SetText => load(f, Args::List(args).get(0) as Handle),
        Do::Ignore => {}
    }
    true
}

pub(super) fn open() -> bool { FIELD.lock().open }
impl Field {
    fn add(&mut self, c: char) {
        let mut units = [0; 2];
        let units = c.encode_utf16(&mut units);
        if self.len + units.len() > self.limit { return; }
        self.text[self.len..][..units.len()].copy_from_slice(units);
        self.len += units.len();
        self.changed = true;
    }
}
/// Give a key press, with Android's meta state in the upper half, to the open
/// field. Returns false if there is none.
pub(super) fn typed(code: u32, character: u32) -> bool {
    let f = &mut *FIELD.lock();
    if !f.open { return false; }
    let key = (code & 0xffff) as i32;
    match key {
        COPY | CUT if code >> 16 & CTRL != 0 => if !f.secret && f.len > 0 {
            clipboard::copy(&f.text[..f.len]);
            if key == CUT { f.len = 0; f.changed = true; }
        },
        PASTE if code >> 16 & CTRL != 0 => {
            clipboard::text(|text| for c in text.chars() {
                match c {
                    '\n' if f.multiline => f.add(c),
                    '\n' | '\t' => f.add(' '),
                    _ if c.is_control() => {}
                    _ => f.add(c),
                }
            });
        }
        // Give the game two frames to take over the text before it is submitted.
        ENTER | KEYPAD_ENTER if !f.multiline => { f.changed = true; f.enter = 3; }
        ESCAPE => { f.enter = 0; f.end = End::Canceled; f.open = false; }
        BACKSPACE => if f.len > 0 {
            // Remove both halves of a surrogate pair.
            f.len -= if f.len > 1 && f.text[f.len - 1] & 0xfc00 == 0xdc00 { 2 } else { 1 };
            f.changed = true;
        },
        _ => {
            let character = if key == ENTER || key == KEYPAD_ENTER { Some('\n') } else { char::from_u32(character).filter(|c| !c.is_control()) };
            if let Some(c) = character {
                f.add(c);
                f.changed = true;
            }
        }
    }
    true
}

/// Report changes, as UnityPlayer does on its GL thread before a frame.
pub(super) unsafe fn deliver(env: *mut Env) {
    let submitting = {
        let mut f = FIELD.lock();
        let waiting = f.open && f.enter > 0;
        if waiting { f.enter -= 1; }
        waiting && f.enter == 0
    };
    // The game may replace the text or close the field while submitting.
    if submitting && !patch::submit() {
        let mut f = FIELD.lock();
        if f.open { f.end = End::Done; f.open = false; }
    }
    let (text, end, visible) = {
        let mut f = FIELD.lock();
        let end = core::mem::replace(&mut f.end, End::No);
        let changed = core::mem::take(&mut f.changed) || end == End::Done;
        let text = if changed { pool::intern_units(&f.text[..f.len]).map(|text| (text, f.len)) } else { None };
        let visible = (f.shown != f.open).then_some(f.open);
        f.shown = f.open;
        (text, end, visible)
    };
    if let Some((text, length)) = text {
        tell(env, Tell::Text, text as usize, 0);
        tell(env, Tell::Selection, length, 0);
    }
    if end == End::Canceled { tell(env, Tell::Canceled, 0, 0); }
    if end != End::No { tell(env, Tell::Closed, 0, 0); }
    if let Some(open) = visible { tell(env, Tell::Visible, usize::from(open), 0); }
}
