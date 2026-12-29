//! The platform's certificate authorities, for Unity's TLS check. Unity asks
//! the default TrustManagerFactory for its accepted issuers and reads each
//! certificate's DER bytes. The answers come from the PEM bundle in the guest's
//! system store and never change, so any thread can read them without a frame.
use super::{diag_class, equals, pool, Handle, DIAG_CLASSES};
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
static METHODS: &[(&[u8], &[u8], Get)] = &[
    (b"getDefaultAlgorithm\0", b"()Ljava/lang/String;\0", Get::Algorithm),
    (b"getInstance\0", b"(Ljava/lang/String;)Ljavax/net/ssl/TrustManagerFactory;\0", Get::Factory),
    (b"init\0", b"(Ljava/security/KeyStore;)V\0", Get::Init),
    (b"getTrustManagers\0", b"()[Ljavax/net/ssl/TrustManager;\0", Get::Managers),
    (b"getAcceptedIssuers\0", b"()[Ljava/security/cert/X509Certificate;\0", Get::Issuers),
    (b"getEncoded\0", b"()[B\0", Get::Encoded),
];
static CLASSES: &[&[u8]] = &[
    b"javax/net/ssl/TrustManagerFactory\0", b"javax/net/ssl/X509TrustManager\0", b"javax/net/ssl/TrustManager\0",
    b"java/security/cert/Certificate\0", b"java/security/cert/X509Certificate\0", b"java/security/KeyStore\0",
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
pub(super) unsafe fn class(name: *const c_char) -> Option<Handle> {
    let known = CLASSES.iter().find(|n| equals(name, n))?;
    DIAG_CLASSES.iter().find(|n| *n == known).map(|n| n.as_ptr() as Handle)
}
pub(super) unsafe fn instance(h: Handle, class: Handle) -> Option<bool> {
    if !object(h) { return None; }
    let names: &[&[u8]] = if h == at(&FACTORY) { &CLASSES[..1] } else if h == at(&MANAGER) { &CLASSES[1..3] }
        else if certificate(h).is_some() { &CLASSES[3..5] } else { &[] };
    Some(diag_class(class) && names.iter().any(|n| equals(class.cast(), n)))
}
pub(super) unsafe fn method(name: *const c_char, sig: *const c_char) -> Option<Handle> {
    METHODS.iter().find(|m| equals(name, m.0) && equals(sig, m.1)).map(|m| ptr::from_ref(m) as Handle)
}
/// `None` when the method belongs to somebody else.
pub(super) unsafe fn call(target: Handle, method: Handle) -> Option<Handle> {
    let get = METHODS.iter().find(|m| ptr::from_ref(*m) as Handle == method)?.2;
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
