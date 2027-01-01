//! The ID that Android gives an app on a device. Each save has its own: random,
//! made when the app first asks, and kept with the keychain. Without one, an app
//! cannot make a guest account.
use super::{args::Args, classes, keychain, log::note, methods::{self, method, Method}, pool, Handle};
use core::{ffi::{c_char, CStr}, ptr};
use ddb_system::File;

#[derive(Clone, Copy)]
enum Do { Resolver, Name, Read }
static METHODS: &[Method<Do>] = &[
    method(c"getContentResolver", c"()Landroid/content/ContentResolver;", Do::Resolver),
    method(c"ANDROID_ID", c"Ljava/lang/String;", Do::Name),
    method(c"getString", c"(Landroid/content/ContentResolver;Ljava/lang/String;)Ljava/lang/String;", Do::Read),
];
const NAME: &[u8] = b"android_id";
const KEPT: &[u8] = b"droidbridge.android_id";

fn id() -> Option<Handle> {
    let key = pool::intern_bytes(KEPT)?;
    let known = keychain::get(key);
    if Some(known) != pool::intern_bytes(b"") { return Some(known); }
    let mut random = [0; 8];
    if !File::open(c"/dev/urandom")?.read_exact(&mut random) { return None; }
    let mut text = [0; 16];
    for (i, digit) in text.iter_mut().enumerate() { *digit = b"0123456789abcdef"[usize::from(random[i / 2] >> (4 * (i % 2)) & 15)]; }
    let made = pool::intern_bytes(&text)?;
    // SAFETY: Both are texts of the pool.
    if !unsafe { keychain::set(key, made) } { note("the ID of the device is not kept"); }
    Some(made)
}
pub(super) unsafe fn method_id(name: *const c_char, signature: *const c_char) -> Option<Handle> { methods::find(METHODS, name, signature) }
pub(super) unsafe fn call(method: Handle, args: Args) -> Option<Handle> {
    match methods::get(METHODS, method)? {
        // It is only passed back, so its class can stand for it.
        Do::Resolver => classes::find(c"android/content/ContentResolver"),
        Do::Read => {
            let name = args.handle(1);
            // The other settings have no value, as on a device where nobody set them.
            Some(if pool::contains(name) && CStr::from_ptr(name.cast()).to_bytes() == NAME { id()? } else { ptr::null_mut() })
        }
        Do::Name => None,
    }
}
pub(super) fn static_field(field: Handle) -> Option<Handle> {
    matches!(methods::get(METHODS, field)?, Do::Name).then(|| pool::intern_bytes(NAME)).flatten()
}
