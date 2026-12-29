//! `ASensorManager`: this device has no sensors. An app can still make queues for their
//! events, but nothing ever comes.
use crate::{looper::{ALooper_acquire, ALooper_forThread, ALooper_release}, put, table::Table, Handle};
use core::{ffi::{c_char, c_void}, ptr};
use ddb_system::Mutex;

const INVALID: i32 = -22; // EINVAL
/// The address of the only manager.
static MANAGER: u8 = 0;
/// The looper of each queue.
static QUEUES: Mutex<Table<usize, 8>> = Mutex::new(Table::new(6));

#[no_mangle] pub extern "C" fn ASensorManager_getInstance() -> Handle { ptr::from_ref(&MANAGER).cast_mut().cast() }
/// # Safety
/// `list` is null or a place for a list.
#[no_mangle]
pub unsafe extern "C" fn ASensorManager_getSensorList(manager: Handle, list: *mut *const Handle) -> i32 {
    if manager != ASensorManager_getInstance() || list.is_null() { return INVALID; }
    // SAFETY: The caller promises this.
    unsafe { put(list, ptr::null()); }
    0
}
#[no_mangle] pub extern "C" fn ASensorManager_getDefaultSensor(_: Handle, _: i32) -> Handle { ptr::null_mut() }
#[no_mangle]
pub extern "C" fn ASensorManager_createEventQueue(manager: Handle, looper: Handle, ident: i32, callback: *const c_void, _: Handle) -> Handle {
    let own = !looper.is_null() && looper == ALooper_forThread();
    if manager != ASensorManager_getInstance() || !own || (callback.is_null() && ident < 0) { return ptr::null_mut(); }
    let Some(queue) = QUEUES.lock().insert(looper.addr()) else { return ptr::null_mut(); };
    ALooper_acquire(looper);
    queue
}
#[no_mangle]
pub extern "C" fn ASensorManager_destroyEventQueue(manager: Handle, queue: Handle) -> i32 {
    if manager != ASensorManager_getInstance() { return INVALID; }
    let Some(looper) = QUEUES.lock().remove(queue) else { return INVALID; };
    ALooper_release(ptr::without_provenance_mut(looper));
    0
}
#[no_mangle] pub extern "C" fn ASensorEventQueue_hasEvents(queue: Handle) -> i32 { if QUEUES.lock().get(queue).is_some() { 0 } else { INVALID } }
#[no_mangle] pub extern "C" fn ASensorEventQueue_getEvents(queue: Handle, _: Handle, _: usize) -> isize { ASensorEventQueue_hasEvents(queue) as isize }

// No app can have a sensor, so these only get wrong ones.
#[no_mangle] pub extern "C" fn ASensorEventQueue_enableSensor(_: Handle, _: Handle) -> i32 { INVALID }
#[no_mangle] pub extern "C" fn ASensorEventQueue_disableSensor(_: Handle, _: Handle) -> i32 { INVALID }
#[no_mangle] pub extern "C" fn ASensorEventQueue_setEventRate(_: Handle, _: Handle, _: i32) -> i32 { INVALID }
#[no_mangle] pub extern "C" fn ASensor_getName(_: Handle) -> *const c_char { ptr::null() }
#[no_mangle] pub extern "C" fn ASensor_getVendor(_: Handle) -> *const c_char { ptr::null() }
#[no_mangle] pub extern "C" fn ASensor_getResolution(_: Handle) -> f32 { f32::NAN }
#[no_mangle] pub extern "C" fn ASensor_getMinDelay(_: Handle) -> i32 { INVALID }
#[no_mangle] pub extern "C" fn ASensor_getType(_: Handle) -> i32 { -1 }
