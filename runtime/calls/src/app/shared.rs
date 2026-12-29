//! Memory that Java and the app both see.
//!
//! What Java makes comes from an area that both have. When the app gives Java a piece of its
//! own memory, the pages under it become a part of the shared file, at the place that has the
//! same number as their address. The app does not notice.
use super::{give_up, mmap, pread, pwrite, READ_WRITE, SHARED};
use crate::link::{ARENA, ARENA_AT, FILE, PAGE};
use core::{ffi::c_void, ptr, sync::atomic::{AtomicUsize, Ordering}};

const FIXED: i32 = 0x10;

/// Where the app sees Java's area.
pub fn arena() -> usize {
    static PLACE: AtomicUsize = AtomicUsize::new(0);
    let known = PLACE.load(Ordering::Acquire);
    if known != 0 { return known; }
    // SAFETY: The system picks the place.
    let new = unsafe { mmap(ptr::null_mut(), ARENA, READ_WRITE, SHARED, FILE, ARENA_AT as i64) }.addr();
    if new == usize::MAX { give_up(format_args!("DDB no room for Java's buffers")); }
    // Another thread may have been faster. Then this one stays unused.
    match PLACE.compare_exchange(0, new, Ordering::AcqRel, Ordering::Acquire) { Ok(_) => new, Err(other) => other }
}

/// Make this piece visible to Java, if it is not yet.
///
/// # Safety
/// The piece is memory of the app that nobody else uses meanwhile. Others that write to the
/// same first or last page at this very moment could lose that.
pub unsafe fn share(start: u64, size: u64) {
    if size == 0 { return; }
    let (first, last) = (start / PAGE, (start + size - 1) / PAGE);
    let mut page = first;
    while page <= last {
        // SAFETY: The caller promises that this is there.
        if unsafe { is_shared((page * PAGE).max(start)) } { page += 1; continue; }
        let from = page;
        // SAFETY: As above.
        while page <= last && (page == from || !unsafe { is_shared(page * PAGE) }) { page += 1; }
        let (at, length) = (from * PAGE, ((page - from) * PAGE) as usize);
        let place = ptr::with_exposed_provenance_mut::<c_void>(at as usize);
        let mut done = 0;
        while done < length {
            // SAFETY: These pages are there, since a part of each is.
            let wrote = unsafe { pwrite(FILE, place.byte_add(done), length - done, at as i64 + done as i64) };
            if wrote <= 0 { give_up(format_args!("DDB no memory for a buffer")); }
            done += wrote as usize;
        }
        // SAFETY: This puts the same contents in the same place.
        if unsafe { mmap(place, length, READ_WRITE, SHARED | FIXED, FILE, at as i64) } != place { give_up(format_args!("DDB no room for a buffer")); }
    }
}

/// If this memory is a part of the file: then a change there is one here too.
///
/// # Safety
/// The byte belongs to the caller.
unsafe fn is_shared(address: u64) -> bool {
    let byte = ptr::with_exposed_provenance::<u8>(address as usize);
    // The memory may be only for reading, so the change is made in the file.
    let mut in_file = 0u8;
    // SAFETY: There is room for one byte.
    if unsafe { pread(FILE, ptr::from_mut(&mut in_file).cast(), 1, address as i64) } != 1 { return false; }
    // SAFETY: The caller promises this.
    if unsafe { byte.read_volatile() } != in_file { return false; }
    let put = |value: u8| {
        // SAFETY: There is one byte.
        unsafe { pwrite(FILE, ptr::from_ref(&value).cast(), 1, address as i64) == 1 }
    };
    if !put(!in_file) { return false; }
    // SAFETY: As above.
    let same = unsafe { byte.read_volatile() } == !in_file;
    put(in_file) && same
}
