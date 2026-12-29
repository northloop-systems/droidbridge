//! The Java side of the Play Games plugin. It asks its bridge for a sign-in
//! token and waits for a callback. When the user has signed in on the host, the
//! short-lived credentials for this app are in a file and are passed on.
//! Otherwise this reports what a device without the service reports, so the game
//! can offer its own account. Achievements and other services stay unavailable.
use super::{diag_class, diag_text, equals, find_class, pool, Env, Handle, Kept, DIAG_CLASSES};
use core::{ffi::{c_char, c_void, CStr}, ptr, sync::atomic::{AtomicPtr, Ordering}};
use ddb_system::{File, Mutex};

/// CommonStatusCodes.API_NOT_CONNECTED.
const UNAVAILABLE: i32 = 17;

/// Arguments of a variadic JNI call or of its jvalue-array form.
#[derive(Clone, Copy)]
pub(super) enum Args { List(Handle), Values(*const c_void) }
impl Args {
    /// General-purpose argument `n`. No supported method takes floats.
    pub(super) unsafe fn get(self, n: usize) -> i64 {
        #[repr(C)] struct Va { stack: *const i64, top: *const u8, fp: *const u8, offset: i32, v: i32 }
        match self {
            Args::Values(v) => if v.is_null() { 0 } else { *v.cast::<i64>().add(n) },
            Args::List(list) => {
                let Some(a) = list.cast::<Va>().as_ref() else { return 0; };
                let at = a.offset + 8 * n as i32;
                if a.offset < 0 && at < 0 { *a.top.offset(at as isize).cast::<i64>() }
                else { *a.stack.add(if a.offset < 0 { (at / 8) as usize } else { n }) }
            }
        }
    }
}

/// Objects of the fake services. A handle is an address in `OBJECTS`.
#[derive(Clone, Copy, PartialEq)]
enum Is {
    Activity, View, Pending, Token, Account, Client, List, AllDone, PlayerTask, FlagTask, NoTask,
    Player, Flag, Error, Ads,
}
static OBJECTS: &[(Is, &[u8])] = &[
    (Is::Activity, b"com/unity3d/player/UnityPlayerActivity\0"),
    (Is::View, b"android/view/View\0"),
    (Is::Pending, b"com/google/games/bridge/TokenPendingResult\0"),
    (Is::Token, b"com/google/games/bridge/TokenResult\0"),
    (Is::Account, b"com/google/android/gms/auth/api/signin/GoogleSignInAccount\0"),
    (Is::Client, b"com/google/android/gms/games/PlayersClient\0"),
    (Is::List, b"java/util/ArrayList\0"),
    (Is::AllDone, TASK), (Is::PlayerTask, TASK), (Is::FlagTask, TASK), (Is::NoTask, TASK),
    (Is::Player, b"com/google/android/gms/games/Player\0"),
    (Is::Flag, b"java/lang/Boolean\0"),
    (Is::Error, b"com/google/android/gms/common/api/ApiException\0"),
    (Is::Ads, ADS),
];
/// The game starts its advertising SDK as a step of signing in, and an exception
/// there ends the sign-in. This SDK exists but never has anything to show.
const ADS: &[u8] = b"com/ironsource/unity/androidbridge/LevelPlayBridge\0";
const TASK: &[u8] = b"com/google/android/gms/tasks/Task\0";
const TOKEN: &[u8] = b"com/google/games/bridge/TokenResult\0";
const PLAYER: &[u8] = b"com/google/android/gms/games/Player\0";
const CLIENT: &[u8] = b"com/google/android/gms/games/PlayersClient\0";
const GAMES: &[u8] = b"com/google/android/gms/games/Games\0";
const HELPER: &[u8] = b"com/google/games/bridge/HelperFragment\0";
const ERROR: &[u8] = b"com/google/android/gms/common/api/ApiException\0";

/// `Object[]` passed to a callback, one per waiting callback.
const WAITS: usize = 16;
#[derive(Clone, Copy)]
struct Wait { key: i64, name: &'static [u8], value: Kept }
static WAITING: Mutex<[Wait; WAITS]> = Mutex::new([Wait { key: 0, name: b"\0", value: Kept::NONE }; WAITS]);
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

const REFLECTION: &[u8] = b"com/unity3d/player/ReflectionHelper\0";
#[derive(Clone, Copy, PartialEq)]
enum Get {
    Fetch, Listen(&'static [u8]), Status, Text(&'static [u8]), Class, Name, FindMethod, FindField, FindNew,
    FieldType, NewProxy, New, Give(Is), Result, Successful, Nothing, Yes, Message,
}
/// Owner class, name and meaning.
static METHODS: &[(&[u8], &[u8], Get)] = &[
    (b"com/unity3d/player/UnityPlayer\0", b"currentActivity\0", Get::Give(Is::Activity)),
    (ADS, b"getInstance\0", Get::Give(Is::Ads)),
    (HELPER, b"fetchToken\0", Get::Fetch),
    (HELPER, b"getDecorView\0", Get::Give(Is::View)),
    (HELPER, b"createInvisibleView\0", Get::Give(Is::View)),
    (HELPER, b"signOut\0", Get::Nothing),
    (b"com/google/games/bridge/TokenPendingResult\0", b"setResultCallback\0", Get::Listen(b"onResult\0")),
    (TOKEN, b"getStatusCode\0", Get::Status),
    (TOKEN, b"getAccount\0", Get::Give(Is::Account)),
    (TOKEN, b"getAuthCode\0", Get::Nothing),
    (TOKEN, b"getEmail\0", Get::Text(b"email")),
    (TOKEN, b"getIdToken\0", Get::Text(b"id_token")),
    (GAMES, b"getPlayersClient\0", Get::Give(Is::Client)),
    (GAMES, b"getGamesClient\0", Get::Give(Is::Client)),
    (GAMES, b"getVideosClient\0", Get::Give(Is::Client)),
    (GAMES, b"getAchievementsClient\0", Get::Give(Is::Client)),
    (GAMES, b"getEventsClient\0", Get::Give(Is::Client)),
    (GAMES, b"getSnapshotsClient\0", Get::Give(Is::Client)),
    (GAMES, b"getLeaderboardsClient\0", Get::Give(Is::Client)),
    (GAMES, b"getPlayerStatsClient\0", Get::Give(Is::Client)),
    (CLIENT, b"getCurrentPlayer\0", Get::Give(Is::PlayerTask)),
    (CLIENT, b"isCaptureSupported\0", Get::Give(Is::FlagTask)),
    (CLIENT, b"getActivationHint\0", Get::Give(Is::NoTask)),
    (CLIENT, b"setViewForPopups\0", Get::Give(Is::NoTask)),
    (CLIENT, b"load\0", Get::Give(Is::NoTask)),
    (b"java/util/ArrayList\0", b"<init>\0", Get::New),
    (b"java/util/ArrayList\0", b"add\0", Get::Yes),
    (b"com/google/android/gms/tasks/Tasks\0", b"whenAll\0", Get::Give(Is::AllDone)),
    (TASK, b"addOnCompleteListener\0", Get::Listen(b"onComplete\0")),
    (TASK, b"addOnSuccessListener\0", Get::Listen(b"onSuccess\0")),
    (TASK, b"addOnFailureListener\0", Get::Listen(b"onFailure\0")),
    (TASK, b"isSuccessful\0", Get::Successful),
    (TASK, b"isCanceled\0", Get::Nothing),
    (TASK, b"getException\0", Get::Give(Is::Error)),
    (TASK, b"getResult\0", Get::Result),
    (b"java/lang/Boolean\0", b"booleanValue\0", Get::Nothing),
    (PLAYER, b"getDisplayName\0", Get::Text(b"display_name")),
    (PLAYER, b"getPlayerId\0", Get::Text(b"player_id")),
    (PLAYER, b"getIconImageUrl\0", Get::Text(b"icon")),
    (ERROR, b"getStatusCode\0", Get::Status),
    (ERROR, b"toString\0", Get::Message),
    (b"java/lang/Class\0", b"getName\0", Get::Name),
    (REFLECTION, b"getMethodID\0", Get::FindMethod),
    (REFLECTION, b"getFieldID\0", Get::FindField),
    (REFLECTION, b"getConstructorID\0", Get::FindNew),
    (REFLECTION, b"getFieldSignature\0", Get::FieldType),
    (REFLECTION, b"newProxyInstance\0", Get::NewProxy),
];
static GET_CLASS: (&[u8], &[u8], Get) = (b"\0", b"getClass\0", Get::Class);

/// Every other method of the advertising SDK.
static NO_ADS: (&[u8], &[u8], Get) = (ADS, b"\0", Get::Nothing);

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
unsafe fn known(name: *const c_char) -> Option<Handle> {
    DIAG_CLASSES.iter().find(|n| equals(name, n)).map(|n| n.as_ptr() as Handle)
}
pub(super) fn object(h: Handle) -> bool {
    what(h).is_some() || proxy(h).is_some() || getter(h).is_some() || arguments(h).is_some()
}
pub(super) unsafe fn class(h: Handle) -> Option<Handle> {
    if let Some((_, interface)) = proxy(h) { return Some(interface); }
    let is = what(h)?;
    known(OBJECTS.iter().find(|o| o.0 == is)?.1.as_ptr().cast())
}
pub(super) fn length(h: Handle) -> Option<i32> { arguments(h).map(|_| 1) }
pub(super) fn element(h: Handle, index: i32) -> Option<Handle> {
    let i = arguments(h)?;
    Some(if index == 0 { WAITING.lock()[i].value.0 } else { ptr::null_mut() })
}
pub(super) fn capture(function: Handle) { INVOKE.store(function, Ordering::Relaxed); }

pub(super) unsafe fn method(class: Handle, name: *const c_char) -> Option<Handle> {
    if !diag_class(class) || name.is_null() { return None; }
    if equals(name, GET_CLASS.1) && OBJECTS.iter().any(|o| equals(class.cast(), o.1)) {
        return Some(ptr::from_ref(&GET_CLASS) as Handle);
    }
    METHODS.iter().find(|m| equals(class.cast(), m.0) && equals(name, m.1)).map(|m| ptr::from_ref(m) as Handle)
        .or_else(|| equals(class.cast(), ADS).then(|| ptr::from_ref(&NO_ADS) as Handle))
}
pub(super) unsafe fn field(field: Handle) -> Option<Handle> {
    (getter(field)? == Get::Give(Is::Activity)).then(|| give(Is::Activity))
}
/// Queue a callback for the main loop, as Play Services does.
unsafe fn listen(task: Handle, name: &'static [u8], listener: Handle) {
    let Some((key, _)) = proxy(listener) else { return; };
    let value = match (what(task), name) {
        (Some(Is::Pending), _) => give(Is::Token),
        // A failed task never reports success, and the other way round.
        (Some(Is::NoTask), b"onSuccess\0") => return,
        (Some(Is::NoTask), b"onFailure\0") => give(Is::Error),
        (_, b"onFailure\0") => return,
        _ => task,
    };
    match WAITING.lock().iter_mut().find(|wait| wait.key == 0) {
        Some(wait) => *wait = Wait { key, name, value: Kept(value) },
        None => diag_text(b"Play Games: too many callbacks\0".as_ptr().cast()),
    }
}
pub(super) unsafe fn create(class: Handle, method: Handle) -> Option<Handle> {
    (getter(method)? == Get::New && equals(class.cast(), b"java/util/ArrayList\0")).then(|| give(Is::List))
}
pub(super) unsafe fn call(target: Handle, method: Handle, args: Args) -> Option<Handle> {
    let none = ptr::null_mut();
    Some(match getter(method)? {
        Get::Fetch => {
            diag_text(b"Play Games: sign-in requested\0".as_ptr().cast());
            diag_text(if load_account() { b"Play Games: account available\0".as_ptr() } else { b"Play Games: no account\0".as_ptr() }.cast());
            if args.get(2) as u8 != 0 { diag_text(b"Play Games: a server auth code was requested\0".as_ptr().cast()); }
            give(Is::Pending)
        }
        Get::Give(Is::Account) if !signed_in() => none,
        Get::Give(is) => give(is),
        Get::Listen(name) => { listen(target, name, args.get(0) as Handle); target }
        Get::Result => match what(target) { Some(Is::PlayerTask) => give(Is::Player), Some(Is::FlagTask) => give(Is::Flag), _ => none },
        Get::Text(name) => ACCOUNT.lock().value(name).map_or(none, text),
        Get::Message => text(b"com.google.android.gms.common.api.ApiException: 17: API_NOT_CONNECTED"),
        Get::Class => class(target).unwrap_or(DIAG_CLASSES[1].as_ptr() as Handle),
        Get::Name if diag_class(target) => {
            let mut name = [0u8; 256];
            let bytes = CStr::from_ptr(target.cast()).to_bytes();
            if bytes.len() > 255 { return Some(none); }
            for (to, from) in name.iter_mut().zip(bytes) { *to = if *from == b'/' { b'.' } else { *from }; }
            text(&name[..bytes.len()])
        }
        // A reflected member is the same handle as its ID.
        Get::FindMethod | Get::FindField => self::method(args.get(0) as Handle, args.get(1) as *const c_char).unwrap_or(none),
        Get::FindNew => self::method(args.get(0) as Handle, b"<init>\0".as_ptr().cast()).unwrap_or(none),
        Get::FieldType => text(b"Landroid/app/Activity;"),
        Get::NewProxy => {
            let mut listeners = LISTENERS.lock();
            let i = listeners.made % PROXIES;
            listeners.made += 1;
            listeners.all[i] = (args.get(1), Kept(args.get(2) as Handle));
            token(&PROXY_TOKENS, i)
        }
        _ => none,
    })
}
pub(super) unsafe fn call_int(target: Handle, method: Handle) -> Option<i32> {
    Some(match getter(method)? {
        Get::Status if what(target) == Some(Is::Token) && signed_in() => 0,
        Get::Status => UNAVAILABLE,
        Get::Successful => i32::from(what(target) != Some(Is::NoTask)),
        Get::Yes => 1,
        _ => 0,
    })
}
pub(super) unsafe fn call_void(target: Handle, method: Handle, args: Args) {
    if let Some(Get::Listen(name)) = getter(method) { listen(target, name, args.get(0) as Handle); }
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
        diag_text(wait.name.as_ptr().cast());
        invoke(env, find_class(env, REFLECTION.as_ptr().cast()), wait.key, text(&wait.name[..wait.name.len() - 1]), token(&WAIT_TOKENS, i));
        WAITING.lock()[i].key = 0;
    }
}
