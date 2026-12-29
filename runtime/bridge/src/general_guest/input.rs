//! Pointer and keyboard input. The display library may export `ddb_pointer_next`; each event it returns becomes a MotionEvent or a
//! KeyEvent whose getters are answered here. Unity can read an event after the
//! native call returns, so events live in a small ring instead of a call-scoped
//! token. Keys typed while a text field is open go to `softinput` instead.
use super::{anything, args::Args, classes, log::note, methods::{self, method, Method}, patch, pool, softinput, Env, Handle, Registered};
use core::{ffi::{c_char, c_void, CStr}, ptr, sync::atomic::{AtomicPtr, Ordering}};
use ddb_system::{uptime, Library, Mutex, Once};

type Next = unsafe extern "C" fn(*mut i32, *mut f32, *mut f32) -> i32;
type Inject = unsafe extern "system" fn(*mut Env, Handle, Handle, i32) -> u8;

#[derive(Clone, Copy)]
struct Event { action: i32, x: f32, y: f32, time: i64, down: i64, key: i32, meta: i32, typed: i32, repeat: i32, wheel: f32 }
impl Event {
    const NONE: Event = Event { action: 0, x: 0.0, y: 0.0, time: 0, down: 0, key: 0, meta: 0, typed: 0, repeat: 0, wheel: 0.0 };
}

const RING: usize = 256;
/// One object for each event of the ring.
static TOKENS: [u8; RING] = [0; RING];
struct Ring { events: [Event; RING], sent: usize }
static SENT: Mutex<Ring> = Mutex::new(Ring { events: [Event::NONE; RING], sent: 0 });
static INJECT: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
/// `None` if the display library has no input.
static NEXT: Once<Option<Next>> = Once::new();

// The pointer is a mouse. As a touch screen, each click would make the game
// leave its keyboard controls.
const MOUSE: i32 = 0x2002;
const MOUSE_TOOL: i32 = 3;
const DOWN: i32 = 0;
const UP: i32 = 1;
const DRAG: i32 = 2;
const HOVER: i32 = 7;
const SCROLL: i32 = 8;
const KEYBOARD: i32 = 0x101;
/// Record actions from this value on are key events: down, then up.
const KEY_DOWN: i32 = 16;
/// The window has another size: its width and height as raw bits.
const WINDOW: i32 = 32;
/// Android key code.
const ESCAPE: u32 = 111;
const KEYS: usize = 320;
struct Keys {
    /// When each held key went down, or 0, and how often it has repeated.
    held: [(i64, i32); KEYS],
    /// The character each key last typed: the viewer knows the real layout.
    typed: [i32; KEYS],
}
static BOARD: Mutex<Keys> = Mutex::new(Keys { held: [(0, 0); KEYS], typed: [0; KEYS] });
/// The KeyCharacterMap of every device.
static LAYOUT: u8 = 0;
/// KeyCharacterMap.VIRTUAL_KEYBOARD. Unity takes other devices for gamepads.
const KEYBOARD_DEVICE: i32 = -1;

#[derive(Clone, Copy, PartialEq)]
enum Get { Action, One, Zero, Source, ToolType, Time, X, Y, Pressure, None, AxisAt, Obtain, Recycle, Down, Key, Meta, Typed, Repeat, Text, Device, Layout, Character, Buttons }

/// Everything libunity looks up on MotionEvent, KeyEvent and InputEvent.
static METHODS: &[Method<Get>] = &[
    method(c"getAction", c"()I", Get::Action), method(c"getActionMasked", c"()I", Get::Action),
    method(c"getActionIndex", c"()I", Get::Zero), method(c"getPointerCount", c"()I", Get::One),
    method(c"getPointerId", c"(I)I", Get::Zero), method(c"getToolType", c"(I)I", Get::ToolType),
    method(c"getSource", c"()I", Get::Source), method(c"getDeviceId", c"()I", Get::Device),
    method(c"getFlags", c"()I", Get::Zero), method(c"getMetaState", c"()I", Get::Meta),
    method(c"getButtonState", c"()I", Get::Buttons), method(c"getHistorySize", c"()I", Get::Zero),
    method(c"getEventTime", c"()J", Get::Time), method(c"getDownTime", c"()J", Get::Down),
    method(c"getHistoricalEventTime", c"(I)J", Get::Time),
    method(c"getX", c"(I)F", Get::X), method(c"getY", c"(I)F", Get::Y),
    method(c"getPressure", c"(I)F", Get::Pressure), method(c"getPressure", c"()F", Get::Pressure),
    method(c"getSize", c"(I)F", Get::None), method(c"getOrientation", c"()F", Get::None),
    method(c"getTouchMajor", c"(I)F", Get::None), method(c"getTouchMinor", c"(I)F", Get::None),
    method(c"getAxisValue", c"(I)F", Get::AxisAt), method(c"getAxisValue", c"(II)F", Get::AxisAt),
    method(c"obtain", c"(Landroid/view/MotionEvent;)Landroid/view/MotionEvent;", Get::Obtain),
    method(c"recycle", c"()V", Get::Recycle),
    method(c"<init>", c"(Landroid/view/KeyEvent;)V", Get::Obtain),
    method(c"getKeyCode", c"()I", Get::Key), method(c"getScanCode", c"()I", Get::Zero),
    method(c"getRepeatCount", c"()I", Get::Repeat),
    method(c"getUnicodeChar", c"()I", Get::Typed), method(c"getUnicodeChar", c"(I)I", Get::Typed),
    method(c"load", c"(I)Landroid/view/KeyCharacterMap;", Get::Layout), method(c"get", c"(II)I", Get::Character),
    method(c"getCharacters", c"()Ljava/lang/String;", Get::Text),
];

pub(super) unsafe fn capture(native: &Registered) {
    if native.is(c"com/unity3d/player/UnityPlayer", c"nativeInjectEvent", c"(Landroid/view/InputEvent;I)Z") { INJECT.store(native.function, Ordering::Relaxed); }
}

fn token(i: usize) -> Handle { ptr::from_ref(&TOKENS[i]) as Handle }
fn find(h: Handle) -> Option<Event> {
    let i = (h as usize).checked_sub(token(0) as usize).filter(|i| *i < RING)?;
    Some(SENT.lock().events[i])
}
fn layout(h: Handle) -> bool { h == ptr::from_ref(&LAYOUT) as Handle }
pub(super) fn object(h: Handle) -> bool { layout(h) || find(h).is_some() }
/// The Java class of an event.
pub(super) fn class(h: Handle) -> Option<&'static CStr> {
    if layout(h) { return Some(c"android/view/KeyCharacterMap"); }
    find(h).map(|e| if e.key != 0 { c"android/view/KeyEvent" } else { c"android/view/MotionEvent" })
}

static CLASSES: [&CStr; 4] = [c"android/view/MotionEvent", c"android/view/KeyEvent", c"android/view/InputEvent", c"android/view/KeyCharacterMap"];
pub(super) unsafe fn method_id(class: Handle, name: *const c_char, signature: *const c_char) -> Option<Handle> {
    classes::name(class).filter(|class| CLASSES.contains(class)).and_then(|_| methods::find(METHODS, name, signature))
}
fn getter(method: Handle) -> Option<Get> { methods::get(METHODS, method) }

pub(super) unsafe fn call_int(object: Handle, method: Handle, args: Args) -> i32 {
    if layout(object) && getter(method) == Some(Get::Character) {
        return usize::try_from(args.get(0) as i32).ok().filter(|k| *k < KEYS).map_or(0, |k| BOARD.lock().typed[k]);
    }
    let Some(event) = find(object) else { return 0; };
    match getter(method) {
        Some(Get::Action) => event.action,
        Some(Get::One) => 1,
        Some(Get::Source) => if event.key != 0 { KEYBOARD } else { MOUSE },
        Some(Get::ToolType) => MOUSE_TOOL,
        // The primary button, while it is held.
        Some(Get::Buttons) => i32::from(matches!(event.action, DOWN | DRAG)),
        Some(Get::Device) => if event.key != 0 { KEYBOARD_DEVICE } else { 0 },
        Some(Get::Key) => event.key,
        Some(Get::Meta) => event.meta,
        Some(Get::Typed) => event.typed,
        Some(Get::Repeat) => event.repeat,
        _ => 0,
    }
}
pub(super) unsafe fn call_float(object: Handle, method: Handle, args: Args) -> f32 {
    let Some(event) = find(object) else { return 0.0; };
    let pressure = if matches!(event.action, DOWN | DRAG) { 1.0 } else { 0.0 };
    match getter(method) {
        Some(Get::X) => event.x,
        Some(Get::Y) => event.y,
        Some(Get::Pressure) => pressure,
        // AXIS_X, AXIS_Y, AXIS_PRESSURE and AXIS_VSCROLL.
        Some(Get::AxisAt) => match args.get(0) as i32 { 0 => event.x, 1 => event.y, 2 => pressure, 9 => event.wheel, _ => 0.0 },
        _ => 0.0,
    }
}
pub(super) fn call_long(object: Handle, method: Handle) -> i64 {
    match (find(object), getter(method)) {
        (Some(event), Some(Get::Time)) => event.time,
        (Some(event), Some(Get::Down)) => event.down,
        _ => 0,
    }
}
/// Answer a method that returns an object, if it is one of these.
pub(super) unsafe fn call(method: Handle, args: Args) -> Option<Handle> {
    match getter(method)? {
        Get::Layout => Some(ptr::from_ref(&LAYOUT) as Handle),
        // Only KeyEvents that carry no key code have characters.
        Get::Text => pool::intern_bytes(b""),
        // A copy may share the original: ring entries never change while in use.
        Get::Obtain => Some(args.handle(0)).filter(|source| object(*source)),
        _ => None,
    }
}

/// Turn a key record into an event. The viewer packs the Android key code and
/// meta state into the first value and the typed character into the second.
fn key(action: i32, code: u32, typed: u32, time: i64) -> Option<Event> {
    let (key, meta) = ((code & 0xffff) as i32, (code >> 16) as i32);
    let i = usize::try_from(key).ok().filter(|k| (1..KEYS).contains(k))?;
    let Keys { held, typed: characters } = &mut *BOARD.lock();
    let held = &mut held[i];
    let up = action != KEY_DOWN;
    if !up { characters[i] = typed as i32; }
    // A release without a press, such as one typed into a text field.
    if up && held.0 == 0 { return None; }
    if held.0 == 0 { *held = (time, 0); } else if !up { held.1 += 1; }
    let event = Event { action: i32::from(up), time, down: held.0, key, meta, typed: typed as i32,
        repeat: if up { 0 } else { held.1 }, ..Event::NONE };
    if up { *held = (0, 0); }
    Some(event)
}

fn held(code: u32) -> bool { BOARD.lock().held.get((code & 0xffff) as usize).is_some_and(|key| key.0 != 0) }

unsafe fn send(env: *mut Env, inject: Inject, event: Event) {
    let i = {
        let mut ring = SENT.lock();
        let i = ring.sent % RING;
        ring.sent = ring.sent.wrapping_add(1);
        ring.events[i] = event;
        i
    };
    // The app asks for the event's values during this call.
    if inject(env, anything(), token(i), 0) == 0 { note("input event refused"); }
}

/// Hand waiting input to Unity, as its View does before a frame.
pub(super) unsafe fn deliver(env: *mut Env) {
    let inject = INJECT.load(Ordering::Relaxed);
    if inject.is_null() { return; }
    let find = || Library::open(c"/fixture/libEGL.so")?.symbol(c"ddb_pointer_next");
    let Some(Some(next)) = NEXT.get_or(|| Some(find().map(|next| core::mem::transmute::<ptr::NonNull<_>, Next>(next)))) else { return; };
    let inject: Inject = core::mem::transmute(inject);
    static POINTER: Mutex<(f32, f32)> = Mutex::new((0.0, 0.0));
    // A mouse can report far more moves than there are frames; the last counts.
    let mut moved: Option<Event> = None;
    // An app sees one turn of the wheel per frame, so add up the steps.
    let mut turned = 0.0;
    for _ in 0..RING / 2 {
        let (mut action, mut x, mut y) = (0, 0.0f32, 0.0f32);
        if next(&mut action, &mut x, &mut y) == 0 { break; }
        if action == WINDOW { patch::resize(x.to_bits() as i32, y.to_bits() as i32); continue; }
        let time = uptime() / 1_000_000;
        let event = if action == KEY_DOWN || action == KEY_DOWN + 1 {
            let code = x.to_bits();
            if action == KEY_DOWN && !held(code) && patch::key((code & 0xffff) as i32, (code >> 16) as i32, softinput::open()) {
                // The patch dealt with what the field was for.
                if code & 0xffff == ESCAPE { softinput::typed(ESCAPE, 0); }
                let _ = key(action, x.to_bits(), 0, time); // Its repeats are not new presses.
                continue;
            }
            // A key held since before the field opened does not type into it.
            if action == KEY_DOWN && !held(x.to_bits()) && softinput::typed(x.to_bits(), y.to_bits()) { continue; }
            let Some(event) = key(action, x.to_bits(), y.to_bits(), time) else { continue; };
            event
        } else {
            if !matches!(action, DOWN | UP | DRAG | HOVER | SCROLL) || !x.is_finite() || !y.is_finite() { continue; }
            if action == SCROLL { turned += y; continue; }
            *POINTER.lock() = (x, y);
            Event { action, x, y, time, down: time, ..Event::NONE }
        };
        if event.key == 0 && matches!(action, DRAG | HOVER) {
            if let Some(last) = moved.filter(|last| last.action != action) { send(env, inject, last); }
            moved = Some(event);
            continue;
        }
        if let Some(last) = moved.take() { send(env, inject, last); }
        send(env, inject, event);
    }
    if let Some(last) = moved { send(env, inject, last); }
    if turned != 0.0 {
        let time = uptime() / 1_000_000;
        let (x, y) = *POINTER.lock();
        send(env, inject, Event { action: SCROLL, x, y, time, down: time, wheel: turned, ..Event::NONE });
    }
    softinput::deliver(env);
}
