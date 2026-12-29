//! Memory that Java and the app both see: what Java makes for both, and pieces of the app's own.
use super::{give_up, jni::{Env, Object}, map};
use crate::link::{at, jni::{BUFFER_ADDRESS, NEW_BUFFER}, ARENA, ARENA_AT};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

/// Mapping each piece alone would be too many, so this maps what is around it too. Only what is
/// used takes memory.
const WINDOW: u64 = 64 << 20;
struct Window { start: u64, size: u64, place: usize }
static WINDOWS: Mutex<Vec<Window>> = Mutex::new(Vec::new());
fn windows() -> MutexGuard<'static, Vec<Window>> { WINDOWS.lock().unwrap_or_else(PoisonError::into_inner) }

static PLACE: OnceLock<usize> = OnceLock::new();
fn buffer(env: Env, place: usize, size: u64) -> Object {
    // SAFETY: The memory is there and stays.
    Object(unsafe { env.plain(NEW_BUFFER, [place as u64, size, 0, 0]) })
}
fn arena_place() -> usize { *PLACE.get_or_init(|| map(ARENA_AT, ARENA).unwrap_or_else(|| give_up("no room for Java's buffers")).expose_provenance()) }
pub fn arena(env: Env) -> Object { buffer(env, arena_place(), ARENA as u64) }
/// A buffer of its own with this part. Java keeps those together that share a buffer.
pub fn of_arena(env: Env, at: u64, size: u64) -> Object {
    if at.checked_add(size).is_none_or(|end| end > ARENA as u64) { return Object::NONE; }
    buffer(env, arena_place() + at as usize, size)
}
/// Where a buffer is in it.
pub fn in_arena(env: Env, buffer: Object) -> Option<u64> {
    // SAFETY: It takes any buffer.
    let place = unsafe { env.plain(BUFFER_ADDRESS, [buffer.0, 0, 0, 0]) };
    place.checked_sub(arena_place() as u64).filter(|at| place != 0 && *at < ARENA as u64)
}
/// A buffer with this memory of the app, which is in the file already.
pub fn of_app(env: Env, start: u64, size: u64) -> Object {
    let mut all = windows();
    let known = all.iter().find(|window| window.start <= start && start + size <= window.start + window.size);
    let place = known.map(|window| window.place + (start - window.start) as usize).unwrap_or_else(|| {
        let first = start / WINDOW * WINDOW;
        let whole = (start + size).next_multiple_of(WINDOW) - first;
        let place = map(first, whole as usize).unwrap_or_else(|| give_up("no room for the app's buffers")).expose_provenance();
        all.push(Window { start: first, size: whole, place });
        place + (start - first) as usize
    });
    drop(all);
    buffer(env, place, size)
}
/// Where the app sees a buffer.
pub fn find(env: Env, buffer: Object) -> [u64; 2] {
    // SAFETY: It takes any buffer.
    let place = unsafe { env.plain(BUFFER_ADDRESS, [buffer.0, 0, 0, 0]) };
    let within = |start: usize, size: u64| place.checked_sub(start as u64).filter(|at| *at < size);
    if place == 0 { return [at::NOWHERE, 0]; }
    if let Some(at) = PLACE.get().and_then(|start| within(*start, ARENA as u64)) { return [at::ARENA, at]; }
    if let Some(at) = windows().iter().find_map(|window| Some(window.start + within(window.place, window.size)?)) { return [at::APP, at]; }
    eprintln!("DDB the app asks for a buffer of Java that it cannot see");
    [at::NOWHERE, 0]
}
