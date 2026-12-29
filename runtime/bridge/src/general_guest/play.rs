//! The Java side of the Play Games plugin. It asks its bridge for a sign-in
//! token and waits for a callback. When the user has signed in on the host, the
//! short-lived credentials for this app are in a file and are passed on.
//! Otherwise this reports what a device without the service reports, so the game
//! can offer its own account. Achievements and other services stay unavailable.
use super::{super::equals, args::Args, classes, log::{note, note_text}, pool, Env, Handle, Kept, Registered};
use core::{ffi::{c_char, c_void, CStr}, ptr, sync::atomic::{AtomicPtr, Ordering}};
use ddb_system::{File, Mutex};

/// CommonStatusCodes.API_NOT_CONNECTED.
const UNAVAILABLE: i32 = 17;

/// Objects of the fake services. A handle is an address in `OBJECTS`.
#[derive(Clone, Copy, PartialEq)]
enum Is {
    Activity, View, Pending, Token, Account, Client, List, AllDone, PlayerTask, FlagTask, NoTask,
    Player, Flag, Error, Ads,
}
static OBJECTS: &[(Is, &CStr)] = &[
    (Is::Activity, c"com/unity3d/player/UnityPlayerActivity"),
    (Is::View, c"android/view/View"),
    (Is::Pending, c"com/google/games/bridge/TokenPendingResult"),
    (Is::Token, c"com/google/games/bridge/TokenResult"),
    (Is::Account, c"com/google/android/gms/auth/api/signin/GoogleSignInAccount"),
    (Is::Client, c"com/google/android/gms/games/PlayersClient"),
    (Is::List, c"java/util/ArrayList"),
    (Is::AllDone, TASK), (Is::PlayerTask, TASK), (Is::FlagTask, TASK), (Is::NoTask, TASK),
    (Is::Player, c"com/google/android/gms/games/Player"),
    (Is::Flag, c"java/lang/Boolean"),
    (Is::Error, c"com/google/android/gms/common/api/ApiException"),
    (Is::Ads, ADS),
];
/// The game starts its advertising SDK as a step of signing in, and an exception
/// there ends the sign-in. This SDK exists but never has anything to show.
const ADS: &CStr = c"com/ironsource/unity/androidbridge/LevelPlayBridge";
const TASK: &CStr = c"com/google/android/gms/tasks/Task";
const TOKEN: &CStr = c"com/google/games/bridge/TokenResult";
const PLAYER: &CStr = c"com/google/android/gms/games/Player";
const CLIENT: &CStr = c"com/google/android/gms/games/PlayersClient";
const GAMES: &CStr = c"com/google/android/gms/games/Games";
const HELPER: &CStr = c"com/google/games/bridge/HelperFragment";
const ERROR: &CStr = c"com/google/android/gms/common/api/ApiException";

/// `Object[]` passed to a callback, one per waiting callback.
const WAITS: usize = 16;
#[derive(Clone, Copy)]
struct Wait { key: i64, name: &'static CStr, value: Kept }
static WAITING: Mutex<[Wait; WAITS]> = Mutex::new([Wait { key: 0, name: c"", value: Kept::NONE }; WAITS]);
/// One object for each of them.
static WAIT_TOKENS: [u8; WAITS] = [0; WAITS];
const PROXIES: usize = 64;
/// The game's listeners: the key and the interface of each.
struct Listeners { all: [(i64, Kept); PROXIES], made: usize }
static LISTENERS: Mutex<Listeners> = Mutex::new(Listeners { all: [(0, Kept::NONE); PROXIES], made: 0 });
/// One object for each of them.
static PROXY_TOKENS: [u8; PROXIES] = [0; PROXIES];
static INVOKE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
fn token(tokens: &'static [u8], i: usize) -> Handle { ptr::from_ref(&tokens[i]) as Handle }
fn which(tokens: &'static [u8], h: Handle) -> Option<usize> {
    (h as usize).checked_sub(tokens.as_ptr() as usize).filter(|i| *i < tokens.len())
}

const REFLECTION: &CStr = c"com/unity3d/player/ReflectionHelper";
#[derive(Clone, Copy, PartialEq)]
enum Get {
    Fetch, Listen(&'static CStr), Status, Text(&'static [u8]), Class, Name, FindMethod, FindField, FindNew,
    FieldType, NewProxy, New, Give(Is), Result, Successful, Nothing, Yes, Message,
}
/// Owner class, name and meaning.
static METHODS: &[(&CStr, &CStr, Get)] = &[
    (c"com/unity3d/player/UnityPlayer", c"currentActivity", Get::Give(Is::Activity)),
    (ADS, c"getInstance", Get::Give(Is::Ads)),
    (HELPER, c"fetchToken", Get::Fetch),
    (HELPER, c"getDecorView", Get::Give(Is::View)),
    (HELPER, c"createInvisibleView", Get::Give(Is::View)),
    (HELPER, c"signOut", Get::Nothing),
    (c"com/google/games/bridge/TokenPendingResult", c"setResultCallback", Get::Listen(c"onResult")),
    (TOKEN, c"getStatusCode", Get::Status),
    (TOKEN, c"getAccount", Get::Give(Is::Account)),
    (TOKEN, c"getAuthCode", Get::Nothing),
    (TOKEN, c"getEmail", Get::Text(b"email")),
    (TOKEN, c"getIdToken", Get::Text(b"id_token")),
    (GAMES, c"getPlayersClient", Get::Give(Is::Client)),
    (GAMES, c"getGamesClient", Get::Give(Is::Client)),
    (GAMES, c"getVideosClient", Get::Give(Is::Client)),
    (GAMES, c"getAchievementsClient", Get::Give(Is::Client)),
    (GAMES, c"getEventsClient", Get::Give(Is::Client)),
    (GAMES, c"getSnapshotsClient", Get::Give(Is::Client)),
    (GAMES, c"getLeaderboardsClient", Get::Give(Is::Client)),
    (GAMES, c"getPlayerStatsClient", Get::Give(Is::Client)),
    (CLIENT, c"getCurrentPlayer", Get::Give(Is::PlayerTask)),
    (CLIENT, c"isCaptureSupported", Get::Give(Is::FlagTask)),
    (CLIENT, c"getActivationHint", Get::Give(Is::NoTask)),
    (CLIENT, c"setViewForPopups", Get::Give(Is::NoTask)),
    (CLIENT, c"load", Get::Give(Is::NoTask)),
    (c"java/util/ArrayList", c"<init>", Get::New),
    (c"java/util/ArrayList", c"add", Get::Yes),
    (c"com/google/android/gms/tasks/Tasks", c"whenAll", Get::Give(Is::AllDone)),
    (TASK, c"addOnCompleteListener", Get::Listen(c"onComplete")),
    (TASK, c"addOnSuccessListener", Get::Listen(c"onSuccess")),
    (TASK, c"addOnFailureListener", Get::Listen(c"onFailure")),
    (TASK, c"isSuccessful", Get::Successful),
    (TASK, c"isCanceled", Get::Nothing),
    (TASK, c"getException", Get::Give(Is::Error)),
    (TASK, c"getResult", Get::Result),
    (c"java/lang/Boolean", c"booleanValue", Get::Nothing),
    (PLAYER, c"getDisplayName", Get::Text(b"display_name")),
    (PLAYER, c"getPlayerId", Get::Text(b"player_id")),
    (PLAYER, c"getIconImageUrl", Get::Text(b"icon")),
    (ERROR, c"getStatusCode", Get::Status),
    (ERROR, c"toString", Get::Message),
    (c"java/lang/Class", c"getName", Get::Name),
    (REFLECTION, c"getMethodID", Get::FindMethod),
    (REFLECTION, c"getFieldID", Get::FindField),
    (REFLECTION, c"getConstructorID", Get::FindNew),
    (REFLECTION, c"getFieldSignature", Get::FieldType),
    (REFLECTION, c"newProxyInstance", Get::NewProxy),
];
static GET_CLASS: (&CStr, &CStr, Get) = (c"", c"getClass", Get::Class);

/// Every other method of the advertising SDK.
static NO_ADS: (&CStr, &CStr, Get) = (ADS, c"", Get::Nothing);

/// `name=value` lines the host prepared for this app.
struct Account { text: [u8; 1 << 16], size: usize }
static ACCOUNT: Mutex<Account> = Mutex::new(Account { text: [0; 1 << 16], size: 0 });
impl Account {
    /// A value that is there and not empty.
    fn value(&self, name: &[u8]) -> Option<&[u8]> {
        self.text[..self.size].split(|&b| b == b'\n')
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(b"=")).filter(|v| !v.is_empty())
    }
}
fn load_account() -> bool {
    let account = &mut *ACCOUNT.lock();
    account.size = File::open(c"/ddb-live/google").map_or(0, |file| file.read_all(&mut account.text));
    account.value(b"id_token").is_some()
}
fn signed_in() -> bool { ACCOUNT.lock().value(b"id_token").is_some() }
fn text(bytes: &[u8]) -> Handle { pool::intern_bytes(bytes).unwrap_or(ptr::null_mut()) }

fn give(is: Is) -> Handle {
    OBJECTS.iter().find(|o| o.0 == is).map_or(ptr::null_mut(), |o| ptr::from_ref(o) as Handle)
}
fn what(h: Handle) -> Option<Is> { OBJECTS.iter().find(|o| ptr::from_ref(*o) as Handle == h).map(|o| o.0) }
fn arguments(h: Handle) -> Option<usize> { which(&WAIT_TOKENS, h) }
fn proxy(h: Handle) -> Option<(i64, Handle)> {
    let i = which(&PROXY_TOKENS, h)?;
    let listeners = LISTENERS.lock();
    (i < listeners.made).then(|| (listeners.all[i].0, listeners.all[i].1.0))
}
fn getter(method: Handle) -> Option<Get> {
    METHODS.iter().chain([&GET_CLASS, &NO_ADS]).find(|m| ptr::from_ref(*m) as Handle == method).map(|m| m.2)
}
pub(super) fn object(h: Handle) -> bool {
    what(h).is_some() || proxy(h).is_some() || getter(h).is_some() || arguments(h).is_some()
}
pub(super) fn class(h: Handle) -> Option<Handle> {
    if let Some((_, interface)) = proxy(h) { return Some(interface); }
    let is = what(h)?;
    classes::find(OBJECTS.iter().find(|o| o.0 == is)?.1)
}
pub(super) fn length(h: Handle) -> Option<i32> { arguments(h).map(|_| 1) }
pub(super) fn element(h: Handle, index: i32) -> Option<Handle> {
    let i = arguments(h)?;
    Some(if index == 0 { WAITING.lock()[i].value.0 } else { ptr::null_mut() })
}
pub(super) unsafe fn capture(native: &Registered) {
    if native.is(REFLECTION, c"nativeProxyInvoke", c"(JLjava/lang/String;[Ljava/lang/Object;)Ljava/lang/Object;") { INVOKE.store(native.function, Ordering::Relaxed); }
}

pub(super) unsafe fn method_id(class: Handle, name: *const c_char) -> Option<Handle> {
    let class = classes::name(class)?;
    if equals(name, GET_CLASS.1) && OBJECTS.iter().any(|o| o.1 == class) { return Some(ptr::from_ref(&GET_CLASS) as Handle); }
    METHODS.iter().find(|m| m.0 == class && equals(name, m.1)).or((class == ADS && !name.is_null()).then_some(&NO_ADS)).map(|m| ptr::from_ref(m) as Handle)
}
pub(super) fn field(field: Handle) -> Option<Handle> {
    (getter(field)? == Get::Give(Is::Activity)).then(|| give(Is::Activity))
}
/// Queue a callback for the main loop, as Play Services does.
fn listen(task: Handle, name: &'static CStr, listener: Handle) {
    let Some((key, _)) = proxy(listener) else { return; };
    let (success, failure) = (name == c"onSuccess", name == c"onFailure");
    let value = match what(task) {
        Some(Is::Pending) => give(Is::Token),
        // A failed task never reports success, and the other way round.
        Some(Is::NoTask) if success => return,
        Some(Is::NoTask) if failure => give(Is::Error),
        _ if failure => return,
        _ => task,
    };
    match WAITING.lock().iter_mut().find(|wait| wait.key == 0) {
        Some(wait) => *wait = Wait { key, name, value: Kept(value) },
        None => note("Play Games: too many callbacks"),
    }
}
pub(super) fn create(class: Handle, method: Handle) -> Option<Handle> {
    (getter(method)? == Get::New && classes::is(class, c"java/util/ArrayList")).then(|| give(Is::List))
}
pub(super) unsafe fn call(target: Handle, method: Handle, args: Args) -> Option<Handle> {
    let none = ptr::null_mut();
    Some(match getter(method)? {
        Get::Fetch => {
            note("Play Games: sign-in requested");
            note(if load_account() { "Play Games: account available" } else { "Play Games: no account" });
            if args.get(2) as u8 != 0 { note("Play Games: a server auth code was requested"); }
            give(Is::Pending)
        }
        Get::Give(Is::Account) if !signed_in() => none,
        Get::Give(is) => give(is),
        Get::Listen(name) => { listen(target, name, args.handle(0)); target }
        Get::Result => match what(target) { Some(Is::PlayerTask) => give(Is::Player), Some(Is::FlagTask) => give(Is::Flag), _ => none },
        Get::Text(name) => ACCOUNT.lock().value(name).map_or(none, text),
        Get::Message => text(b"com.google.android.gms.common.api.ApiException: 17: API_NOT_CONNECTED"),
        Get::Class => class(target).or_else(|| classes::find(c"java/lang/Class")).unwrap_or(none),
        Get::Name => {
            let Some(class) = classes::name(target).map(CStr::to_bytes) else { return Some(none); };
            let mut name = [0; 256];
            let Some(name) = name.get_mut(..class.len()) else { return Some(none); };
            for (to, from) in name.iter_mut().zip(class) { *to = if *from == b'/' { b'.' } else { *from }; }
            text(name)
        }
        // A reflected member is the same handle as its ID.
        Get::FindMethod | Get::FindField => method_id(args.handle(0), args.handle(1).cast()).unwrap_or(none),
        Get::FindNew => method_id(args.handle(0), c"<init>".as_ptr()).unwrap_or(none),
        Get::FieldType => text(b"Landroid/app/Activity;"),
        Get::NewProxy => {
            let mut listeners = LISTENERS.lock();
            let i = listeners.made % PROXIES;
            listeners.made += 1;
            listeners.all[i] = (args.get(1), Kept(args.handle(2)));
            token(&PROXY_TOKENS, i)
        }
        _ => none,
    })
}
pub(super) fn call_int(target: Handle, method: Handle) -> Option<i32> {
    Some(match getter(method)? {
        Get::Status if what(target) == Some(Is::Token) && signed_in() => 0,
        Get::Status => UNAVAILABLE,
        Get::Successful => i32::from(what(target) != Some(Is::NoTask)),
        Get::Yes => 1,
        _ => 0,
    })
}
pub(super) unsafe fn call_void(target: Handle, method: Handle, args: Args) {
    if let Some(Get::Listen(name)) = getter(method) { listen(target, name, args.handle(0)); }
}
/// Callbacks run on the main thread after the request returned, as in Java.
pub(super) unsafe fn deliver(env: *mut Env) {
    let invoke = INVOKE.load(Ordering::Relaxed);
    if invoke.is_null() { return; }
    type Invoke = unsafe extern "system" fn(*mut Env, Handle, i64, Handle, Handle) -> Handle;
    let invoke: Invoke = core::mem::transmute(invoke);
    for i in 0..WAITS {
        // The game may ask for more callbacks meanwhile, so do not keep the lock.
        let wait = WAITING.lock()[i];
        if wait.key == 0 { continue; }
        note_text(wait.name.as_ptr());
        invoke(env, classes::find(REFLECTION).unwrap_or(ptr::null_mut()), wait.key, text(wait.name.to_bytes()), token(&WAIT_TOKENS, i));
        WAITING.lock()[i].key = 0;
    }
}
