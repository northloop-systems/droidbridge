//! The platform's certificate authorities, for Unity's TLS check. Unity asks
//! the default TrustManagerFactory for its accepted issuers and reads each
//! certificate's DER bytes. The answers come from the PEM bundle in the guest's
//! system store and never change, so any thread can read them without a frame.
use super::{classes, methods::{self, method, Method}, pool, Handle};
use core::{ffi::{c_char, CStr}, ptr};
use ddb_system::{Block, File, Once};

const BUNDLE: &CStr = c"/system/etc/security/cacerts/ca-certificates.crt";
const MAX: usize = 512;
struct Bundle {
    der: Block<u8>,
    /// Start and end of each certificate in `der`.
    certificates: [(usize, usize); MAX],
    count: usize,
}
static ALL: Once<Bundle> = Once::new();
/// One object for each certificate.
static TOKENS: [u8; MAX] = [0; MAX];
fn bundle() -> Option<&'static Bundle> { ALL.get() }

static FACTORY: u8 = 1;
static MANAGERS: u8 = 2;
static MANAGER: u8 = 3;
static ISSUERS: u8 = 4;

#[derive(Clone, Copy, PartialEq)]
enum Get { Algorithm, Factory, Init, Managers, Issuers, Encoded }
static METHODS: &[Method<Get>] = &[
    method(c"getDefaultAlgorithm", c"()Ljava/lang/String;", Get::Algorithm),
    method(c"getInstance", c"(Ljava/lang/String;)Ljavax/net/ssl/TrustManagerFactory;", Get::Factory),
    method(c"init", c"(Ljava/security/KeyStore;)V", Get::Init),
    method(c"getTrustManagers", c"()[Ljavax/net/ssl/TrustManager;", Get::Managers),
    method(c"getAcceptedIssuers", c"()[Ljava/security/cert/X509Certificate;", Get::Issuers),
    method(c"getEncoded", c"()[B", Get::Encoded),
];

fn at(value: &'static u8) -> Handle { ptr::from_ref(value) as Handle }

fn read() -> Option<Bundle> {
    let file = File::open(BUNDLE)?;
    let mut all = Bundle { der: Block::new(1 << 20)?, certificates: [(0, 0); MAX], count: 0 };
    let (mut used, mut start) = (0, 0);
    // `header` counts characters of a "-----BEGIN" or "-----END" line.
    let (mut inside, mut header, mut bits, mut held) = (false, 0usize, 0u32, 0u32);
    let mut chunk = [0u8; 4096];
    'file: loop {
        let size = file.read_all(&mut chunk);
        if size == 0 { break; }
        for &c in &chunk[..size] {
            if header > 0 || c == b'-' {
                if header == 5 {
                    if c == b'B' { inside = true; start = used; bits = 0; held = 0; }
                    else if inside {
                        inside = false;
                        if all.count == MAX { break 'file; }
                        all.certificates[all.count] = (start, used);
                        all.count += 1;
                    }
                }
                header = if c == b'\n' { 0 } else { header + 1 };
                continue;
            }
            let digit = match c {
                b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52,
                b'+' => 62, b'/' => 63, _ => continue,
            };
            if !inside { continue; }
            bits = bits << 6 | u32::from(digit);
            held += 6;
            if held >= 8 {
                held -= 8;
                let Some(to) = all.der.get_mut(used) else { break 'file; };
                *to = (bits >> held) as u8;
                used += 1;
            }
        }
    }
    Some(all)
}

fn certificate(h: Handle) -> Option<(&'static Bundle, usize)> {
    let i = (h as usize).checked_sub(TOKENS.as_ptr() as usize)?;
    bundle().filter(|all| i < all.count).map(|all| (all, i))
}
/// Length of a certificate's encoded byte array.
pub(super) fn encoded(h: Handle) -> Option<i32> {
    let all = bundle()?;
    let offset = (h as usize).checked_sub(all.der.as_ptr() as usize)?;
    if offset >= all.der.len() { return None; }
    all.certificates[..all.count].iter().find(|c| c.0 == offset).map(|c| (c.1 - c.0) as i32)
}
pub(super) fn object(h: Handle) -> bool {
    [&FACTORY, &MANAGERS, &MANAGER, &ISSUERS].iter().any(|o| at(o) == h) || certificate(h).is_some()
}
pub(super) fn length(h: Handle) -> Option<i32> {
    if h == at(&MANAGERS) { Some(1) } else if h == at(&ISSUERS) { Some(bundle().map_or(0, |all| all.count as i32)) } else { None }
}
pub(super) fn element(h: Handle, index: i32) -> Option<Handle> {
    let index = usize::try_from(index).ok().filter(|&i| (i as i32) < length(h).unwrap_or(0))?;
    Some(at(if h == at(&MANAGERS) { &MANAGER } else { &TOKENS[index] }))
}
static CLASSES: [&CStr; 6] = [
    c"javax/net/ssl/TrustManagerFactory", c"javax/net/ssl/X509TrustManager", c"javax/net/ssl/TrustManager",
    c"java/security/cert/Certificate", c"java/security/cert/X509Certificate", c"java/security/KeyStore",
];
pub(super) unsafe fn class(name: *const c_char) -> Option<Handle> { classes::find_text(name).filter(|class| classes::name(*class).is_some_and(|name| CLASSES.contains(&name))) }
/// Whether an object is of a class, if it is one of these.
pub(super) fn is_instance(h: Handle, class: &CStr) -> Option<bool> {
    if !object(h) { return None; }
    let own = if h == at(&FACTORY) { &CLASSES[..1] } else if h == at(&MANAGER) { &CLASSES[1..3] } else if certificate(h).is_some() { &CLASSES[3..5] } else { &[] };
    Some(own.contains(&class))
}
pub(super) unsafe fn method_id(name: *const c_char, signature: *const c_char) -> Option<Handle> { methods::find(METHODS, name, signature) }
/// `None` when the method belongs to somebody else.
pub(super) fn call(target: Handle, method: Handle) -> Option<Handle> {
    let get = methods::get(METHODS, method)?;
    Some(match get {
        Get::Algorithm => pool::intern_bytes(b"PKIX").unwrap_or(ptr::null_mut()),
        Get::Factory => at(&FACTORY),
        Get::Managers if target == at(&FACTORY) => at(&MANAGERS),
        Get::Issuers if target == at(&MANAGER) => { ALL.get_or(read); at(&ISSUERS) }
        Get::Encoded => certificate(target).map_or(ptr::null_mut(),
            |(all, i)| ptr::from_ref(&all.der[all.certificates[i].0]) as Handle),
        _ => ptr::null_mut(),
    })
}
