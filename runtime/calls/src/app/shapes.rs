//! What arguments each method of Java takes. JNI only gets this when the app looks a method
//! up, but every call depends on it.
use super::{give_up, malloc};
use crate::link::shape;
use core::{ptr, slice, sync::atomic::{AtomicPtr, AtomicU64, Ordering}};

const PLACES: usize = 1 << 16;
struct Place { method: AtomicU64, shape: AtomicPtr<u8> }
static ALL: [Place; PLACES] = [const { Place { method: AtomicU64::new(0), shape: AtomicPtr::new(ptr::null_mut()) } }; PLACES];

/// The place of this method, or the free one where it belongs.
fn places(method: u64) -> impl Iterator<Item = &'static Place> {
    let first = (method >> 3).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 48;
    (0..PLACES).map(move |i| &ALL[(first as usize + i) % PLACES])
}

pub fn remember(method: u64, signature: &[u8]) {
    if method == 0 || find(method).is_some() { return; }
    // SAFETY: There is more room than letters, and a length of one byte before them.
    let made = unsafe {
        let made = malloc(signature.len() + 1).cast::<u8>();
        if made.is_null() { give_up(format_args!("DDB no memory")); }
        let mut count = 0;
        if shape(signature, |letter| { count += 1; made.add(count).write(letter); }).is_none() || count > 256 { give_up(format_args!("DDB a method has a wrong type")); }
        // Not the result, which the app says itself.
        made.write((count - 1) as u8);
        made
    };
    for place in places(method) {
        match place.method.compare_exchange(0, method, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => { place.shape.store(made, Ordering::Release); return; }
            // Another thread was faster. Its copy is the same.
            Err(other) if other == method => return,
            Err(_) => (),
        }
    }
    give_up(format_args!("DDB the app uses too many methods"));
}

/// The kinds of its arguments.
pub fn find(method: u64) -> Option<&'static [u8]> {
    let place = places(method).take_while(|place| place.method.load(Ordering::Acquire) != 0).find(|place| place.method.load(Ordering::Relaxed) == method)?;
    loop {
        let shape = place.shape.load(Ordering::Acquire);
        // SAFETY: It is as `remember` made it, and stays.
        if !shape.is_null() { return Some(unsafe { slice::from_raw_parts(shape.add(1), shape.read().into()) }); }
        core::hint::spin_loop();
    }
}
