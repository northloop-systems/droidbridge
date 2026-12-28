//! A headless Android device has no physical sensors. Queue ownership still
//! follows the calling thread's real ALooper. No synthetic events are sent.
#![no_std]
use core::{ffi::c_void, ptr, sync::atomic::{AtomicUsize, Ordering}};
type Handle = *mut c_void;
static MANAGER: u8 = 0;
static QUEUES: [AtomicUsize; 8] = [const { AtomicUsize::new(0) }; 8];
extern "C" {
    fn ALooper_forThread() -> Handle;
    fn ALooper_acquire(looper: Handle);
    fn ALooper_release(looper: Handle);
}

#[no_mangle]
pub extern "C" fn ASensorManager_getInstance() -> Handle {
    ptr::addr_of!(MANAGER).cast_mut().cast()
}

#[no_mangle]
pub unsafe extern "C" fn ASensorManager_getSensorList(manager: Handle, list: *mut Handle) -> i32 {
    if manager != ASensorManager_getInstance() || list.is_null() { return -22; }
    list.write(ptr::null_mut());
    0
}

#[no_mangle]
pub extern "C" fn ASensorManager_getDefaultSensor(_: Handle, _: i32) -> Handle { ptr::null_mut() }

#[no_mangle]
pub unsafe extern "C" fn ASensorManager_createEventQueue(
    manager: Handle, looper: Handle, ident: i32, callback: Handle, _: Handle,
) -> Handle {
    if manager != ASensorManager_getInstance() || looper.is_null() || looper != ALooper_forThread()
        || (callback.is_null() && ident < 0) { return ptr::null_mut(); }
    for slot in &QUEUES {
        if slot.compare_exchange(0, looper as usize, Ordering::AcqRel, Ordering::Relaxed).is_ok() {
            ALooper_acquire(looper);
            return ptr::from_ref(slot).cast_mut().cast();
        }
    }
    ptr::null_mut()
}

fn slot(queue: Handle) -> Option<&'static AtomicUsize> {
    QUEUES.iter().find(|s| ptr::from_ref(*s).cast_mut().cast::<c_void>() == queue)
}

#[no_mangle]
pub unsafe extern "C" fn ASensorManager_destroyEventQueue(manager: Handle, queue: Handle) -> i32 {
    if manager != ASensorManager_getInstance() { return -22; }
    let Some(s) = slot(queue) else { return -22; };
    let looper = s.swap(0, Ordering::AcqRel);
    if looper == 0 { return -22; }
    ALooper_release(looper as Handle);
    0
}

#[no_mangle]
pub extern "C" fn ASensorEventQueue_hasEvents(queue: Handle) -> i32 {
    if slot(queue).is_some_and(|s| s.load(Ordering::Acquire) != 0) { 0 } else { -22 }
}
#[no_mangle]
pub extern "C" fn ASensorEventQueue_getEvents(queue: Handle, _: Handle, _: usize) -> isize {
    ASensorEventQueue_hasEvents(queue) as isize
}

// No valid ASensor can be obtained on this device.
#[no_mangle]
pub extern "C" fn ASensorEventQueue_enableSensor(_: Handle, _: Handle) -> i32 { -22 }
#[no_mangle]
pub extern "C" fn ASensorEventQueue_disableSensor(_: Handle, _: Handle) -> i32 { -22 }
#[no_mangle]
pub extern "C" fn ASensorEventQueue_setEventRate(_: Handle, _: Handle, _: i32) -> i32 { -22 }
#[no_mangle]
pub extern "C" fn ASensor_getName(_: Handle) -> Handle { ptr::null_mut() }
#[no_mangle]
pub extern "C" fn ASensor_getVendor(_: Handle) -> Handle { ptr::null_mut() }
#[no_mangle]
pub extern "C" fn ASensor_getResolution(_: Handle) -> f32 { f32::NAN }
#[no_mangle]
pub extern "C" fn ASensor_getMinDelay(_: Handle) -> i32 { -22 }
#[no_mangle]
pub extern "C" fn ASensor_getType(_: Handle) -> i32 { -1 }
