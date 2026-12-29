//! Play Core answers questions about asset packs later, and Unity's Addressables
//! wait for that before they load anything. The packs are installed as split APKs,
//! which Play Core does not manage. Told so, Unity reads them from there.
use super::{anything, args::Args, log::{note, note_text}, methods::{self, method, Method}, pool, Env, Handle, Kept, Registered};
use core::{ffi::{c_char, c_void}, mem::{replace, transmute}, ptr, sync::atomic::{AtomicPtr, Ordering}};
use ddb_system::Mutex;

/// AssetPackErrorCode.PACK_UNAVAILABLE.
const UNAVAILABLE: i32 = -2;
static METHODS: &[Method<()>] = &[method(c"getAssetPackState", c"(Ljava/lang/String;Lcom/unity3d/player/IAssetPackManagerStatusQueryCallback;)V", ())];
static ANSWER: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
/// The packs that the app waits for.
static WAITING: Mutex<[Kept; 4]> = Mutex::new([Kept::NONE; 4]);

pub(super) unsafe fn capture(native: &Registered) {
    if native.is(c"com/unity3d/player/UnityCoreAssetPacksStatusCallbacks", c"nativeStatusQueryResult", c"(Ljava/lang/String;II)V") {
        ANSWER.store(native.function, Ordering::Relaxed);
    }
}
pub(super) unsafe fn method_id(name: *const c_char, signature: *const c_char) -> Option<Handle> { methods::find(METHODS, name, signature) }
/// Answer a void call, or report that the method is not one of these.
pub(super) unsafe fn call(method: Handle, args: Args) -> bool {
    if methods::get(METHODS, method).is_none() { return false; }
    let name = args.handle(0);
    if !pool::contains(name) { return true; }
    match WAITING.lock().iter_mut().find(|w| w.0.is_null()) {
        Some(free) => { *free = Kept(name); note("asset pack state queued"); }
        None => note("asset pack state queue full"),
    }
    true
}
/// Call on the main thread, between frames.
pub(super) unsafe fn deliver(env: *mut Env) {
    let answer = ANSWER.load(Ordering::Relaxed);
    if answer.is_null() { return; }
    let answer: unsafe extern "system" fn(*mut Env, Handle, Handle, i32, i32) = transmute(answer);
    for i in 0..4 {
        // The app may ask again meanwhile, so do not keep the lock.
        let name = replace(&mut WAITING.lock()[i], Kept::NONE).0;
        if name.is_null() { continue; }
        note("asset pack state delivered");
        note_text(name.cast());
        answer(env, anything(), name, 0, UNAVAILABLE);
    }
}
