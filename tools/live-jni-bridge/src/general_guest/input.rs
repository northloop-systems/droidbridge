//! Single-pointer touch input for the package probe. The display library may
//! export `ddb_pointer_next`; each event it returns becomes a MotionEvent whose
//! getters are answered here. Unity can read an event after the native call
//! returns, so events live in a small ring instead of a call-scoped token.
use super::{dlopen, dlsym, diag_class, diag_text, equals, tag, Env, Handle};
use core::{ffi::c_char, ptr};

type Next = unsafe extern "C" fn(*mut i32, *mut f32, *mut f32) -> i32;
type Inject = unsafe extern "system" fn(*mut Env, Handle, Handle, i32) -> u8;

#[derive(Clone, Copy)]
struct Event { action: i32, x: f32, y: f32, time: i64 }

const RING: usize = 64;
static mut EVENTS: [Event; RING] = [Event { action: 0, x: 0.0, y: 0.0, time: 0 }; RING];
static mut SENT: usize = 0;
static mut INJECT: Handle = ptr::null_mut();
static mut NEXT: Option<Next> = None;
static mut SEARCHED: bool = false;

const TOUCHSCREEN: i32 = 0x1002;
const FINGER: i32 = 1;

#[derive(Clone, Copy, PartialEq)]
enum Get { Action, One, Zero, Source, ToolType, Time, X, Y, Pressure, None, AxisAt, Obtain, Recycle }

/// Everything libunity looks up on MotionEvent and InputEvent.
static METHODS: &[(&[u8], &[u8], Get)] = &[
    (b"getAction\0", b"()I\0", Get::Action), (b"getActionMasked\0", b"()I\0", Get::Action),
    (b"getActionIndex\0", b"()I\0", Get::Zero), (b"getPointerCount\0", b"()I\0", Get::One),
    (b"getPointerId\0", b"(I)I\0", Get::Zero), (b"getToolType\0", b"(I)I\0", Get::ToolType),
    (b"getSource\0", b"()I\0", Get::Source), (b"getDeviceId\0", b"()I\0", Get::Zero),
    (b"getFlags\0", b"()I\0", Get::Zero), (b"getMetaState\0", b"()I\0", Get::Zero),
    (b"getButtonState\0", b"()I\0", Get::Zero), (b"getHistorySize\0", b"()I\0", Get::Zero),
    (b"getEventTime\0", b"()J\0", Get::Time), (b"getDownTime\0", b"()J\0", Get::Time),
    (b"getHistoricalEventTime\0", b"(I)J\0", Get::Time),
    (b"getX\0", b"(I)F\0", Get::X), (b"getY\0", b"(I)F\0", Get::Y),
    (b"getPressure\0", b"(I)F\0", Get::Pressure), (b"getPressure\0", b"()F\0", Get::Pressure),
    (b"getSize\0", b"(I)F\0", Get::None), (b"getOrientation\0", b"()F\0", Get::None),
    (b"getTouchMajor\0", b"(I)F\0", Get::None), (b"getTouchMinor\0", b"(I)F\0", Get::None),
    (b"getAxisValue\0", b"(I)F\0", Get::AxisAt), (b"getAxisValue\0", b"(II)F\0", Get::AxisAt),
    (b"obtain\0", b"(Landroid/view/MotionEvent;)Landroid/view/MotionEvent;\0", Get::Obtain),
    (b"recycle\0", b"()V\0", Get::Recycle),
];

pub(super) unsafe fn capture(function: Handle) { INJECT = function; }

unsafe fn find(h: Handle) -> Option<Event> {
    (0..RING).find(|&i| ptr::addr_of_mut!(EVENTS[i]).cast() == h).map(|i| EVENTS[i])
}
pub(super) unsafe fn event(h: Handle) -> bool { find(h).is_some() }

pub(super) unsafe fn method(class: Handle, name: *const c_char, sig: *const c_char) -> Option<Handle> {
    if !diag_class(class) || !(equals(class.cast(), b"android/view/MotionEvent\0")
        || equals(class.cast(), b"android/view/InputEvent\0")) { return None; }
    METHODS.iter().find(|m| equals(name, m.0) && equals(sig, m.1)).map(|m| ptr::from_ref(m) as Handle)
}
fn getter(method: Handle) -> Option<Get> {
    METHODS.iter().find(|m| ptr::from_ref(*m) as Handle == method).map(|m| m.2)
}
/// First general-purpose argument of an AArch64 `va_list`.
unsafe fn argument(args: Handle) -> i64 {
    #[repr(C)] struct Va { stack: *const i64, top: *const u8, fp: *const u8, offset: i32, v: i32 }
    let Some(a) = args.cast::<Va>().as_ref() else { return 0; };
    if a.offset < 0 { *a.top.offset(a.offset as isize).cast::<i64>() } else { *a.stack }
}

pub(super) unsafe extern "system" fn call_int(_: *mut Env, object: Handle, method: Handle, _: Handle) -> i32 {
    let Some(event) = find(object) else { return 0; };
    match getter(method) {
        Some(Get::Action) => event.action,
        Some(Get::One) => 1,
        Some(Get::Source) => TOUCHSCREEN,
        Some(Get::ToolType) => FINGER,
        _ => 0,
    }
}
pub(super) unsafe extern "system" fn call_float(_: *mut Env, object: Handle, method: Handle, args: Handle) -> f32 {
    let Some(event) = find(object) else { return 0.0; };
    let pressure = if event.action == 1 { 0.0 } else { 1.0 };
    match getter(method) {
        Some(Get::X) => event.x,
        Some(Get::Y) => event.y,
        Some(Get::Pressure) => pressure,
        // AXIS_X, AXIS_Y and AXIS_PRESSURE.
        Some(Get::AxisAt) => match argument(args) as i32 { 0 => event.x, 1 => event.y, 2 => pressure, _ => 0.0 },
        _ => 0.0,
    }
}
pub(super) unsafe fn call_long(object: Handle, method: Handle) -> i64 {
    match (find(object), getter(method)) { (Some(event), Some(Get::Time)) => event.time, _ => 0 }
}
/// A copy may share the original: ring entries never change while in use.
pub(super) unsafe fn copied(method: Handle, args: Handle) -> Option<Handle> {
    if getter(method) != Some(Get::Obtain) { return None; }
    let source = argument(args) as Handle;
    Some(if event(source) { source } else { ptr::null_mut() })
}

unsafe fn uptime_millis() -> i64 {
    unsafe extern "C" { fn clock_gettime(clock: i32, out: *mut [i64; 2]) -> i32; }
    let mut now = [0i64; 2];
    if clock_gettime(1, &mut now) != 0 { return 0; }
    now[0] * 1000 + now[1] / 1_000_000
}

/// Hand waiting pointer events to Unity, as its View does before a frame.
pub(super) unsafe fn deliver(env: *mut Env) {
    if INJECT.is_null() { return; }
    if !SEARCHED {
        SEARCHED = true;
        let module = dlopen(b"/fixture/libEGL.so\0".as_ptr(), 2);
        let next = if module.is_null() { ptr::null_mut() } else { dlsym(module, b"ddb_pointer_next\0".as_ptr()) };
        if !next.is_null() { NEXT = Some(core::mem::transmute::<Handle, Next>(next)); }
    }
    let Some(next) = NEXT else { return; };
    let inject: Inject = core::mem::transmute(INJECT);
    for _ in 0..8 {
        let (mut action, mut x, mut y) = (0, 0.0f32, 0.0f32);
        if next(&mut action, &mut x, &mut y) == 0 { return; }
        if !(0..=3).contains(&action) || !x.is_finite() || !y.is_finite() { continue; }
        let i = SENT % RING;
        SENT += 1;
        EVENTS[i] = Event { action, x, y, time: uptime_millis() };
        let accepted = inject(env, tag(3), ptr::addr_of_mut!(EVENTS[i]).cast(), 0);
        if accepted == 0 { diag_text(b"touch event refused\0".as_ptr().cast()); }
    }
}
