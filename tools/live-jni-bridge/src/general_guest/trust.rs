//! The platform's certificate authorities, for Unity's TLS check. Unity asks
//! the default TrustManagerFactory for its accepted issuers and reads each
//! certificate's DER bytes. The answers come from the PEM bundle in the guest's
//! system store and never change, so any thread can read them without a frame.
use super::{diag_class, equals, intern_ascii, Handle, DIAG_CLASSES};
use core::{ffi::c_char, ptr, sync::atomic::{AtomicU8, Ordering}};

const BUNDLE: &[u8] = b"/system/etc/security/cacerts/ca-certificates.crt\0";
const MAX: usize = 512;
static mut DER: [u8; 1 << 20] = [0; 1 << 20];
/// Start and end of each certificate in `DER`.
static mut CERTS: [[u32; 2]; MAX] = [[0; 2]; MAX];
static mut COUNT: usize = 0;
/// 0 = not loaded, 1 = loading, 2 = loaded.
static LOADED: AtomicU8 = AtomicU8::new(0);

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

unsafe extern "C" {
    fn open(path: *const u8, flags: i32, ...) -> i32;
    fn read(fd: i32, out: *mut u8, size: usize) -> isize;
    fn close(fd: i32) -> i32;
    fn sched_yield() -> i32;
}

unsafe fn load() {
    if LOADED.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_err() {
        while LOADED.load(Ordering::Acquire) != 2 { sched_yield(); }
        return;
    }
    decode();
    LOADED.store(2, Ordering::Release);
}
unsafe fn decode() {
    let fd = open(BUNDLE.as_ptr(), 0);
    if fd < 0 { return; }
    let der = ptr::addr_of_mut!(DER).cast::<u8>();
    let (mut used, mut start) = (0usize, 0usize);
    // `header` counts characters of a "-----BEGIN" or "-----END" line.
    let (mut inside, mut header, mut bits, mut held) = (false, 0usize, 0u32, 0u32);
    let mut chunk = [0u8; 4096];
    'file: loop {
        let size = read(fd, chunk.as_mut_ptr(), chunk.len());
        if size <= 0 { break; }
        for &c in &chunk[..size as usize] {
            if header > 0 || c == b'-' {
                if header == 5 {
                    if c == b'B' { inside = true; start = used; bits = 0; held = 0; }
                    else if inside {
                        inside = false;
                        if COUNT == MAX { break 'file; }
                        CERTS[COUNT] = [start as u32, used as u32];
                        COUNT += 1;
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
                if used == 1 << 20 { break 'file; }
                der.add(used).write((bits >> held) as u8);
                used += 1;
            }
        }
    }
    close(fd);
}

unsafe fn certificate(h: Handle) -> Option<usize> {
    let offset = (h as usize).checked_sub(ptr::addr_of!(CERTS) as usize)?;
    (offset % 8 == 0 && offset / 8 < COUNT).then_some(offset / 8)
}
/// Length of a certificate's encoded byte array.
pub(super) unsafe fn encoded(h: Handle) -> Option<i32> {
    let offset = (h as usize).checked_sub(ptr::addr_of!(DER) as usize)?;
    if offset >= 1 << 20 { return None; }
    (0..COUNT).find(|&i| CERTS[i][0] as usize == offset).map(|i| (CERTS[i][1] - CERTS[i][0]) as i32)
}
pub(super) unsafe fn object(h: Handle) -> bool {
    [&FACTORY, &MANAGERS, &MANAGER, &ISSUERS].iter().any(|o| at(o) == h) || certificate(h).is_some()
}
pub(super) unsafe fn length(h: Handle) -> Option<i32> {
    if h == at(&MANAGERS) { Some(1) } else if h == at(&ISSUERS) { Some(COUNT as i32) } else { None }
}
pub(super) unsafe fn element(h: Handle, index: i32) -> Option<Handle> {
    let index = usize::try_from(index).ok().filter(|&i| (i as i32) < length(h).unwrap_or(0))?;
    Some(if h == at(&MANAGERS) { at(&MANAGER) } else { ptr::addr_of_mut!(CERTS[index]).cast() })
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
        Get::Algorithm => intern_ascii(b"PKIX\0".as_ptr().cast()).unwrap_or(ptr::null_mut()),
        Get::Factory => at(&FACTORY),
        Get::Managers if target == at(&FACTORY) => at(&MANAGERS),
        Get::Issuers if target == at(&MANAGER) => { load(); at(&ISSUERS) }
        Get::Encoded => certificate(target).map_or(ptr::null_mut(),
            |i| ptr::addr_of_mut!(DER).cast::<u8>().add(CERTS[i][0] as usize).cast()),
        _ => ptr::null_mut(),
    })
}
