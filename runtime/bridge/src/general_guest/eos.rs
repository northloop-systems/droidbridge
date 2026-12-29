//! The Java half of Epic Online Services. There is no web view for it and no
//! sign-in activity; the app's library does the rest by itself.
use super::{args::Args, classes, inspect, keychain, live, methods::{self, method, Method}, pool, Handle, OnLoadFn, Vm};
use core::{ffi::{c_char, CStr}, mem::transmute, ptr::{null_mut, NonNull}};
use ddb_system::{exists, Library};

const LIBRARY: &CStr = c"/fixture/libEOSSDK.so";
#[derive(Clone, Copy, PartialEq)]
enum Do { Version, Market, Verify, Read, Write, Nothing }
static METHODS: &[Method<Do>] = &[
    method(c"setUserAgent", c"(Ljava/lang/String;)V", Do::Nothing),
    method(c"GetOSVersion", c"()Ljava/lang/String;", Do::Version),
    method(c"GetSalesMarketIdentifier", c"()Ljava/lang/String;", Do::Market),
    method(c"getDeviceOrientation", c"()I", Do::Nothing),
    method(c"LaunchURL", c"(Ljava/lang/String;)J", Do::Nothing),
    method(c"PrewarmURL", c"(Ljava/lang/String;)J", Do::Nothing),
    method(c"verifyPlatformsOptions", c"(Ljava/lang/String;)Z", Do::Verify),
    method(c"Keychain_ReadValue", c"(Ljava/lang/String;)Ljava/lang/String;", Do::Read),
    method(c"Keychain_WriteValue", c"(Ljava/lang/String;Ljava/lang/String;)Z", Do::Write),
    method(c"LoadURL", c"(JJLjava/lang/String;[Ljava/lang/String;Ljava/lang/String;Lcom/epicgames/mobile/eossdk/EOSOverlayWebviewDisplaySettings;)V", Do::Nothing),
    method(c"EndWebview", c"(JJJ)V", Do::Nothing),
    method(c"EvaluateJS", c"(JJJLjava/lang/String;)V", Do::Nothing),
    method(c"GetDPIScale", c"(JJ)F", Do::Nothing),
    method(c"GetDisplaySettings", c"(JJ)Lcom/epicgames/mobile/eossdk/EOSOverlayWebviewDisplaySettings;", Do::Nothing),
    method(c"GetEnabledForNextLaunch", c"()Z", Do::Nothing),
    method(c"GetValidDomains", c"()Ljava/util/List;", Do::Nothing),
    method(c"InvokeJavascriptCallback", c"(Ljava/lang/String;JJZ)V", Do::Nothing),
    method(c"SetDisplaySettings", c"(JJLcom/epicgames/mobile/eossdk/EOSOverlayWebviewDisplaySettings;)Z", Do::Nothing),
    method(c"SetEnabledForNextLaunch", c"(Z)V", Do::Nothing),
    method(c"SetValidDomains", c"([Ljava/lang/String;)V", Do::Nothing),
];
/// The values of its enums. The ID of the field is also its value.
static VALUES: &[Method<()>] = &{
    const STATUS: &CStr = c"Lcom/epicgames/mobile/eossdk/EOSOverlay$BrowserStatus;";
    const CATEGORY: &CStr = c"Lcom/epicgames/mobile/eossdk/EOSLog$Category;";
    const LEVEL: &CStr = c"Lcom/epicgames/mobile/eossdk/EOSLog$Level;";
    [
        method(c"BEGIN_LOAD", STATUS, ()), method(c"CLOSED", STATUS, ()), method(c"CRASHED", STATUS, ()),
        method(c"END_LOAD", STATUS, ()), method(c"LOAD_ERROR", STATUS, ()),
        method(c"EOS", CATEGORY, ()), method(c"EOS_INTERNAL", CATEGORY, ()),
        method(c"OVERLAY", CATEGORY, ()), method(c"OVERLAY_INTERNAL", CATEGORY, ()),
        method(c"DISPLAY", LEVEL, ()), method(c"ERROR", LEVEL, ()), method(c"FATAL", LEVEL, ()), method(c"LOG", LEVEL, ()),
        method(c"VERBOSE", LEVEL, ()), method(c"VERY_VERBOSE", LEVEL, ()), method(c"WARNING", LEVEL, ()),
    ]
};
/// What the library looks up of the classes for its web view, without using it.
static WINDOW_CLASSES: [&CStr; 4] = [c"com/epicgames/mobile/eossdk/EOSOverlayWebviewDisplaySettings", c"android/graphics/Rect", c"java/util/List", c"java/util/ArrayList"];
static WINDOW: &[Method<()>] = &[
    method(c"<init>", c"()V", ()), method(c"size", c"()I", ()), method(c"get", c"(I)Ljava/lang/Object;", ()),
    method(c"addAdditionalHitBoxes", c"(IIII)V", ()), method(c"setHitBox", c"(IIII)V", ()),
    method(c"HitBox", c"Landroid/graphics/Rect;", ()), method(c"AdditionalHitBoxes", c"Ljava/util/List;", ()),
    method(c"ZIndex", c"I", ()), method(c"left", c"I", ()), method(c"right", c"I", ()), method(c"top", c"I", ()), method(c"bottom", c"I", ()),
    method(c"bEnableExclusiveInputMode", c"Z", ()), method(c"bHasCloseButton", c"Z", ()), method(c"bHasDarkenedBackground", c"Z", ()),
    method(c"bHitBox", c"Z", ()), method(c"bIsVisible", c"Z", ()), method(c"bUseSafeArea", c"Z", ()),
];

pub(super) unsafe fn method_id(class: Handle, name: *const c_char, signature: *const c_char) -> Option<Handle> {
    if classes::name(class).is_some_and(|class| WINDOW_CLASSES.contains(&class)) {
        if let Some(member) = methods::find(WINDOW, name, signature) { return Some(member); }
    }
    methods::find(METHODS, name, signature).or_else(|| methods::find(VALUES, name, signature))
}
pub(super) fn object(h: Handle) -> bool { methods::get(VALUES, h).is_some() }
pub(super) unsafe fn call(method: Handle, args: Args) -> Option<Handle> {
    match methods::get(METHODS, method)? {
        Do::Version => pool::intern_bytes(b"15"),
        Do::Market => pool::intern_bytes(b""),
        Do::Read => Some(keychain::get(args.handle(0))),
        _ => None,
    }
}
/// Answer a method that returns a boolean.
pub(super) unsafe fn yes(method: Handle, args: Args) -> bool {
    match methods::get(METHODS, method) {
        Some(Do::Write) => keychain::set(args.handle(0), args.handle(1)),
        // The real one stores the client's ID for the sign-in activity.
        Some(Do::Verify) => true,
        _ => false,
    }
}
/// Its library starts like the app's own, if the app has it.
pub(super) unsafe fn start(vm: *mut Vm) {
    let Some(start) = Library::open(LIBRARY).and_then(|library| library.symbol(c"JNI_OnLoad")) else { return; };
    let _ = transmute::<NonNull<_>, OnLoadFn>(start)(vm, null_mut());
}
/// With a file `verbose` for the session, ask the library to explain its requests.
/// The app sets its own quieter level when it starts, so do it now and then.
pub(super) unsafe fn explain(call: usize) {
    const EVERYTHING: i32 = i32::MAX;
    const VERY_VERBOSE: i32 = 500;
    if !live() || call % 10 > 0 || !exists(c"/ddb-live/verbose") { return; }
    inspect::trace();
    let Some(set) = Library::open(LIBRARY).and_then(|library| library.symbol(c"EOS_Logging_SetLogLevel")) else { return; };
    transmute::<NonNull<_>, unsafe extern "C" fn(i32, i32) -> i32>(set)(EVERYTHING, VERY_VERBOSE);
}
