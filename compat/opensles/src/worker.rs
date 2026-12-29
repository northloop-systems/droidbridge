//! One Bionic pthread per player. The worker owns the transport and never
//! borrows State across a wait, pipe operation, or call into application code.
use super::*;

// LP64 Bionic pthread_mutex_t and pthread_cond_t have zero static initializers.
// Reserve aligned opaque storage (also sufficient for LP64 glibc host tests).
type Storage = [u64; 8];
extern "C" {
    fn pthread_mutex_lock(m: *mut Storage) -> i32;
    fn pthread_mutex_unlock(m: *mut Storage) -> i32;
    fn pthread_cond_wait(c: *mut Storage, m: *mut Storage) -> i32;
    fn pthread_cond_broadcast(c: *mut Storage) -> i32;
    fn pthread_create(
        id: *mut usize,
        attr: *const c_void,
        entry: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
        arg: *mut c_void,
    ) -> i32;
    fn pthread_self() -> usize;
    fn pthread_join(id: usize, result: *mut *mut c_void) -> i32;
    fn pthread_detach(id: usize) -> i32;
    fn usleep(micros: u32) -> i32;
}
struct Global {
    mutex: UnsafeCell<Storage>,
    changed: UnsafeCell<Storage>,
    state: UnsafeCell<State>,
}
// Only a locked Guard grants access to state.
unsafe impl Sync for Global {}
static GLOBAL: Global = Global {
    mutex: UnsafeCell::new([0; 8]),
    changed: UnsafeCell::new([0; 8]),
    state: UnsafeCell::new(State::new()),
};
struct Guard;
impl Guard {
    fn lock() -> Self {
        unsafe {
            pthread_mutex_lock(GLOBAL.mutex.get());
        }
        Self
    }
    fn state(&mut self) -> &mut State {
        unsafe { &mut *GLOBAL.state.get() }
    }
    fn wait(&mut self) {
        unsafe {
            pthread_cond_wait(GLOBAL.changed.get(), GLOBAL.mutex.get());
        }
    }
    fn wake(&self) {
        unsafe {
            pthread_cond_broadcast(GLOBAL.changed.get());
        }
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        unsafe {
            pthread_mutex_unlock(GLOBAL.mutex.get());
        }
    }
}
pub(super) fn with_state(f: impl FnOnce(&mut State) -> ResultCode) -> ResultCode {
    let mut g = Guard::lock();
    let result = f(g.state());
    g.wake();
    result
}

// External control operations serialize after a committed transfer and its
// callback. Give them priority over the next packet. The callback itself can
// control the queue without waiting on its own completion.
pub(super) fn control(f: impl FnOnce(&mut State) -> ResultCode) -> ResultCode {
    let mut g = Guard::lock();
    if g.state().worker != unsafe { pthread_self() } {
        g.state().waiters += 1;
        while g.state().busy {
            g.wait();
        }
        g.state().waiters -= 1;
    }
    let result = f(g.state());
    g.wake();
    result
}

pub(super) unsafe fn destroy(i: usize) {
    let mut g = Guard::lock();
    let external = g.state().worker != pthread_self();
    // Invalidate before waiting. No new player can reuse the singleton while
    // this worker holds a packet or a callback context.
    let s = g.state();
    s.drop_player();
    if i <= MIX_OBJECT {
        s.objects[MIX_OBJECT] = ABSENT;
    }
    if i == ENGINE_OBJECT {
        s.objects[ENGINE_OBJECT] = ABSENT;
    }
    g.wake();
    if external && g.state().worker != 0 {
        // Exactly one caller reaps the worker. Other destroyers wait for
        // that join, including when a callback also destroys its player.
        if !g.state().joining {
            let id = g.state().worker;
            g.state().joining = true;
            drop(g);
            pthread_join(id, ptr::null_mut());
            g = Guard::lock();
            g.state().worker = 0;
            g.state().joining = false;
            g.wake();
            return;
        }
        g.state().waiters += 1;
        while g.state().worker != 0 {
            g.wait();
        }
        g.state().waiters -= 1;
        g.wake();
    }
}

pub(super) unsafe fn start(s: &mut State) -> bool {
    let mut id = 0;
    if s.waiters != 0 || pthread_create(&mut id, ptr::null(), run, ptr::null_mut()) != 0 {
        return false;
    }
    s.worker = id;
    true
}

unsafe extern "C" fn run(_: *mut c_void) -> *mut c_void {
    let mut g = Guard::lock();
    loop {
        let s = g.state();
        if s.objects[PLAYER_OBJECT] == ABSENT {
            if !s.joining {
                // Destruction from our own callback cannot join itself.
                pthread_detach(pthread_self());
                s.worker = 0;
            }
            g.wake();
            return ptr::null_mut();
        }
        if s.failed || s.waiters != 0 || s.play != PLAYING || s.count == 0 {
            g.wait();
            continue;
        }
        let epoch = s.epoch;
        let Some(packet) = s.packets.get(s.head).copied() else {
            s.failed = true;
            continue;
        };
        drop(g);
        // Pace by stereo frame duration. A control change cancels this
        // reservation; no caller waits for more than one 10 ms sleep.
        usleep((packet.size as u32 / 4 * 1000).div_ceil(48));
        g = Guard::lock();
        let s = g.state();
        if !player_ready(s) || epoch != s.epoch || s.waiters != 0 {
            continue;
        }
        let sequence = s.sequence.wrapping_add(1);
        let header = PacketHeader {
            tag: PCM_TAG,
            index: sequence,
            count: (packet.size / 4) as u32,
            payload_size: packet.size as u32,
        };
        s.busy = true;
        drop(g);
        let accepted = header.valid()
            && write_all(&AUDIO_MAGIC.to_le_bytes())
            && write_all(&header.encode())
            && packet.bytes.get(..packet.size).is_some_and(write_all)
            && acknowledge();
        g = Guard::lock();
        let s = g.state();
        if !accepted {
            s.failed = true;
            s.play = STOPPED;
        } else {
            s.sequence = sequence;
            if player_ready(s) {
                s.head = (s.head + 1) % MAX_BUFFERS;
                s.count -= 1;
                s.index = s.index.wrapping_add(1);
                s.consumed_frames = s.consumed_frames.saturating_add(header.count);
                if let Some(callback) = s.callback {
                    let context = s.context;
                    drop(g);
                    callback(queue_itf(), context);
                    g = Guard::lock();
                }
            }
        }
        g.state().busy = false;
        g.wake();
    }
}
