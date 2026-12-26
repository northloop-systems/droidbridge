//! Bounded native ALooper compatibility using the guest kernel's actual poll/eventfd.
#![no_std]
use core::{cell::UnsafeCell, ffi::c_void, ptr, sync::atomic::{AtomicBool, Ordering}};

const MAX_LOOPERS: usize = 16;
const MAX_FDS: usize = 32;
const WAKE: i32 = -1;
const CALLBACK: i32 = -2;
const TIMEOUT: i32 = -3;
const ERROR: i32 = -4;
const INPUT: i32 = 1;
const OUTPUT: i32 = 2;
const POLLIN: i16 = 1;
const POLLOUT: i16 = 4;
type Handle = *mut c_void;
type Callback = unsafe extern "C" fn(i32, i32, Handle) -> i32;

#[repr(C)]
#[derive(Clone, Copy)]
struct PollFd { fd: i32, events: i16, revents: i16 }
const EMPTY_POLL: PollFd = PollFd { fd: -1, events: 0, revents: 0 };

extern "C" {
    fn pthread_key_create(key: *mut u32, destructor: Option<unsafe extern "C" fn(Handle)>) -> i32;
    fn pthread_getspecific(key: u32) -> Handle;
    fn pthread_setspecific(key: u32, value: Handle) -> i32;
    fn eventfd(initial: u32, flags: i32) -> i32;
    fn poll(fds: *mut PollFd, count: usize, timeout: i32) -> i32;
    fn read(fd: i32, dst: Handle, size: usize) -> isize;
    fn write(fd: i32, src: *const c_void, size: usize) -> isize;
    fn close(fd: i32) -> i32;
    fn fcntl(fd: i32, cmd: i32, ...) -> i32;
    fn sched_yield() -> i32;
    fn clock_gettime(clock: i32, time: *mut Timespec) -> i32;
}

#[repr(C)]
struct Timespec { sec: i64, nsec: i64 }

#[derive(Clone, Copy)]
struct Registration {
    fd: i32, ident: i32, events: i32, callback: Option<Callback>, data: usize, serial: u64,
}
const EMPTY_REG: Registration = Registration { fd: -1, ident: 0, events: 0, callback: None, data: 0, serial: 0 };
#[derive(Clone, Copy)]
struct Ready { reg: Registration, events: i32 }
const EMPTY_READY: Ready = Ready { reg: EMPTY_REG, events: 0 };
#[derive(Clone, Copy)]
struct Slot {
    generation: usize, owner: bool, refs: u32, allow_plain: bool, wakefd: i32,
    regs: [Registration; MAX_FDS], pending: [Ready; MAX_FDS],
    pending_next: usize, pending_end: usize, polling: bool, waiting: bool,
}
const EMPTY_SLOT: Slot = Slot {
    generation: 0, owner: false, refs: 0, allow_plain: false, wakefd: -1,
    regs: [EMPTY_REG; MAX_FDS], pending: [EMPTY_READY; MAX_FDS],
    pending_next: 0, pending_end: 0, polling: false, waiting: false,
};

struct State { key: Option<u32>, generation: usize, serial: u64, slots: [Slot; MAX_LOOPERS] }
struct Shared { lock: AtomicBool, state: UnsafeCell<State> }
// Only the owner of the atomic lock accesses state; no blocking poll or user
// callback executes under it. Raw callback data remains an opaque integer.
unsafe impl Sync for Shared {}
static SHARED: Shared = Shared {
    lock: AtomicBool::new(false),
    state: UnsafeCell::new(State { key: None, generation: 0, serial: 0, slots: [EMPTY_SLOT; MAX_LOOPERS] }),
};
struct Guard;
impl Drop for Guard { fn drop(&mut self) { SHARED.lock.store(false, Ordering::Release); } }
fn locked<T>(f: impl FnOnce(&mut State) -> T) -> T {
    while SHARED.lock.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
        unsafe { sched_yield(); }
    }
    let _guard = Guard;
    f(unsafe { &mut *SHARED.state.get() })
}
fn slot(state: &mut State, token: Handle) -> Option<&mut Slot> {
    let value = token as usize;
    let index = (value & 0xff).checked_sub(1)?;
    let s = state.slots.get_mut(index)?;
    if s.wakefd < 0 || s.generation != value >> 8 { return None; }
    Some(s)
}
fn clear_if_unused(s: &mut Slot) {
    if !s.owner && s.refs == 0 {
        unsafe { close(s.wakefd); }
        *s = EMPTY_SLOT;
    }
}
unsafe extern "C" fn thread_died(token: Handle) {
    locked(|state| {
        if let Some(s) = slot(state, token) {
            s.owner = false;
            s.regs = [EMPTY_REG; MAX_FDS];
            s.pending_end = 0;
            s.pending_next = 0;
            clear_if_unused(s);
        }
    });
}
fn notify(s: &Slot) {
    let one = 1u64;
    // Non-blocking eventfd accumulates wakes; saturation already means ready.
    unsafe { write(s.wakefd, (&one as *const u64).cast(), 8); }
}

#[no_mangle]
pub extern "C" fn ALooper_forThread() -> Handle {
    locked(|state| {
        let Some(key) = state.key else { return ptr::null_mut(); };
        let token = unsafe { pthread_getspecific(key) };
        if slot(state, token).is_some_and(|s| s.owner) { token } else { ptr::null_mut() }
    })
}
#[no_mangle]
pub extern "C" fn ALooper_prepare(opts: i32) -> Handle {
    if opts & !1 != 0 { return ptr::null_mut(); }
    locked(|state| {
        let key = if let Some(key) = state.key { key } else {
            let mut key = 0;
            if unsafe { pthread_key_create(&mut key, Some(thread_died)) } != 0 { return ptr::null_mut(); }
            state.key = Some(key);
            key
        };
        let prior = unsafe { pthread_getspecific(key) };
        if slot(state, prior).is_some_and(|s| s.owner) { return prior; }
        let Some(index) = state.slots.iter().position(|s| s.wakefd < 0) else { return ptr::null_mut(); };
        let Some(generation) = state.generation.checked_add(1).filter(|g| *g <= usize::MAX >> 8) else {
            return ptr::null_mut();
        };
        let fd = unsafe { eventfd(0, 0x800 | 0x80000) }; // nonblocking, close-on-exec
        if fd < 0 { return ptr::null_mut(); }
        state.generation = generation;
        state.slots[index] = Slot { generation, owner: true, allow_plain: opts & 1 != 0, wakefd: fd, ..EMPTY_SLOT };
        let token = ((generation << 8) | (index + 1)) as Handle;
        if unsafe { pthread_setspecific(key, token) } != 0 {
            unsafe { close(fd); }
            state.slots[index] = EMPTY_SLOT;
            return ptr::null_mut();
        }
        token
    })
}
#[no_mangle]
pub extern "C" fn ALooper_acquire(token: Handle) {
    locked(|state| if let Some(s) = slot(state, token) { s.refs = s.refs.saturating_add(1); });
}
#[no_mangle]
pub extern "C" fn ALooper_release(token: Handle) {
    locked(|state| if let Some(s) = slot(state, token) {
        if s.refs > 0 { s.refs -= 1; clear_if_unused(s); }
    });
}
#[no_mangle]
pub extern "C" fn ALooper_wake(token: Handle) {
    locked(|state| if let Some(s) = slot(state, token) { if s.owner { notify(s); } });
}
#[no_mangle]
pub extern "C" fn ALooper_addFd(token: Handle, fd: i32, ident: i32, events: i32,
    callback: Option<Callback>, data: Handle) -> i32 {
    if fd < 0 || events & !31 != 0 || events & (INPUT | OUTPUT) == 0
        || unsafe { fcntl(fd, 1) } < 0 { return -1; }
    locked(|state| {
        let Some(serial) = state.serial.checked_add(1) else { return -1; };
        state.serial = serial;
        let Some(s) = slot(state, token).filter(|s| s.owner) else { return -1; };
        if fd == s.wakefd || (callback.is_none() && (!s.allow_plain || ident < 0)) { return -1; }
        let index = s.regs.iter().position(|r| r.fd == fd).or_else(|| s.regs.iter().position(|r| r.fd < 0));
        let Some(i) = index else { return -1; };
        s.regs[i] = Registration { fd, ident, events, callback, data: data as usize, serial };
        if s.waiting { notify(s); }
        1
    })
}
#[no_mangle]
pub extern "C" fn ALooper_removeFd(token: Handle, fd: i32) -> i32 {
    locked(|state| {
        let Some(s) = slot(state, token).filter(|s| s.owner) else { return -1; };
        if fd < 0 { return -1; }
        let Some(i) = s.regs.iter().position(|r| r.fd == fd) else { return 0; };
        s.regs[i] = EMPTY_REG;
        if s.waiting { notify(s); }
        1
    })
}
fn events_for(r: i16) -> i32 {
    let mut out = 0;
    if r & (POLLIN | 2) != 0 { out |= INPUT; }
    if r & POLLOUT != 0 { out |= OUTPUT; }
    if r & 8 != 0 { out |= 4; }
    if r & 16 != 0 { out |= 8; }
    if r & 32 != 0 { out |= 16; }
    out
}
fn still_current(s: &Slot, reg: Registration) -> bool {
    s.regs.iter().any(|r| r.fd == reg.fd && r.serial == reg.serial)
}
fn take_pending(s: &mut Slot) -> Option<Ready> {
    while s.pending_next < s.pending_end {
        let ready = *s.pending.get(s.pending_next)?;
        s.pending_next += 1;
        if still_current(s, ready.reg) { return Some(ready); }
    }
    None
}
unsafe fn result(ready: Ready, fd: *mut i32, events: *mut i32, data: *mut Handle) -> i32 {
    if !fd.is_null() { *fd = ready.reg.fd; }
    if !events.is_null() { *events = ready.events; }
    if !data.is_null() { *data = ready.reg.data as Handle; }
    ready.reg.ident
}
#[no_mangle]
pub unsafe extern "C" fn ALooper_pollOnce(timeout: i32, fd: *mut i32, events: *mut i32, data: *mut Handle) -> i32 {
    if !fd.is_null() { *fd = 0; }
    if !events.is_null() { *events = 0; }
    if !data.is_null() { *data = ptr::null_mut(); }
    let token = ALooper_forThread();
    let mut registrations = [EMPTY_REG; MAX_FDS];
    let mut fds = [EMPTY_POLL; MAX_FDS + 1];
    let mut pending = None;
    let started = locked(|state| {
        let Some(s) = slot(state, token).filter(|s| s.owner && !s.polling) else { return false; };
        pending = take_pending(s);
        if pending.is_none() {
            s.polling = true;
            s.waiting = true;
            registrations = s.regs;
            fds[0] = PollFd { fd: s.wakefd, events: POLLIN, revents: 0 };
            for (i, r) in registrations.iter().enumerate() {
                fds[i+1] = PollFd { fd: r.fd,
                    events: ((if r.events & INPUT != 0 { POLLIN } else { 0 }) |
                             (if r.events & OUTPUT != 0 { POLLOUT } else { 0 })), revents: 0 };
            }
        }
        true
    });
    if !started { return ERROR; }
    if let Some(ready) = pending { return result(ready, fd, events, data); }
    let n = poll(fds.as_mut_ptr(), fds.len(), timeout);
    let mut callbacks = [EMPTY_READY; MAX_FDS];
    let mut ncallbacks = 0;
    let woke = fds[0].revents & POLLIN != 0;
    locked(|state| if let Some(s) = slot(state, token) {
        s.waiting = false;
        if woke { let mut value = 0u64; read(s.wakefd, (&mut value as *mut u64).cast(), 8); }
        s.pending_next = 0; s.pending_end = 0;
        if n > 0 {
            for (i, reg) in registrations.iter().copied().enumerate() {
                let Some(pfd) = fds.get(i+1) else { continue; };
                let event = events_for(pfd.revents);
                if reg.fd < 0 || event == 0 || !still_current(s, reg) { continue; }
                let ready = Ready { reg, events: event };
                if reg.callback.is_some() {
                    if let Some(target) = callbacks.get_mut(ncallbacks) { *target = ready; ncallbacks += 1; }
                } else if let Some(target) = s.pending.get_mut(s.pending_end) {
                    *target = ready; s.pending_end += 1;
                }
            }
        }
    });
    let mut invoked = false;
    for ready in callbacks.iter().take(ncallbacks).copied() {
        let reg = ready.reg;
        if !locked(|state| slot(state, token).is_some_and(|s| still_current(s, reg))) { continue; }
        if let Some(callback) = reg.callback {
            invoked = true;
            let keep = callback(reg.fd, ready.events, reg.data as Handle);
            if keep == 0 {
                locked(|state| if let Some(s) = slot(state, token) {
                    if let Some(i) = s.regs.iter().position(|r| r.fd == reg.fd && r.serial == reg.serial) {
                        s.regs[i] = EMPTY_REG;
                    }
                });
            }
        }
    }
    let ready = locked(|state| slot(state, token).and_then(|s| { s.polling = false; take_pending(s) }));
    if let Some(ready) = ready { return result(ready, fd, events, data); }
    if invoked { CALLBACK } else if n < 0 { ERROR } else if n == 0 { TIMEOUT } else { WAKE }
}
fn millis() -> Option<i64> {
    let mut t = Timespec { sec: 0, nsec: 0 };
    if unsafe { clock_gettime(1, &mut t) } != 0 { return None; }
    t.sec.checked_mul(1000)?.checked_add(t.nsec / 1_000_000)
}
#[no_mangle]
pub unsafe extern "C" fn ALooper_pollAll(timeout: i32, fd: *mut i32, events: *mut i32, data: *mut Handle) -> i32 {
    let start = if timeout >= 0 { millis() } else { None };
    if timeout >= 0 && start.is_none() { return ERROR; }
    let mut wait = timeout;
    loop {
        let r = ALooper_pollOnce(wait, fd, events, data);
        if r != CALLBACK { return r; }
        if let Some(start) = start {
            let Some(now) = millis() else { return ERROR; };
            wait = (i64::from(timeout) - (now - start)).max(0) as i32;
            if wait == 0 { return TIMEOUT; }
        }
    }
}
