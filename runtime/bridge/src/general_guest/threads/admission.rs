// A single per-call epoch and lease state. Closing the gate and checking for
// a live worker is one atomic transition, not two independent observations.
use core::sync::atomic::{AtomicU64, Ordering};
const EPOCH: u64 = 0xffff_ffff_0000_0000;
const CLOSED: u32 = 0;
const IDLE: u32 = 1;

pub(super) struct Admission(AtomicU64);
impl Admission {
    pub(super) const fn new() -> Self { Self(AtomicU64::new(0)) }
    pub(super) fn snapshot(&self) -> u64 { self.0.load(Ordering::Acquire) }
    fn worker(tid: i32) -> Option<u64> {
        (tid > 0).then_some((tid as u32 as u64) + 1)
    }
    pub(super) fn begin(&self, enabled: bool) -> bool {
        let prior = self.snapshot();
        if prior as u32 != CLOSED { return false; }
        let Some(next) = (prior & EPOCH).checked_add(1u64 << 32) else { return false; };
        self.0.compare_exchange(prior, next | u64::from(if enabled { IDLE } else { CLOSED }),
            Ordering::AcqRel, Ordering::Acquire).is_ok()
    }
    pub(super) fn claim(&self, snapshot: u64, tid: i32) -> bool {
        let Some(worker) = Self::worker(tid) else { return false; };
        snapshot as u32 == IDLE && self.0.compare_exchange(snapshot, (snapshot & EPOCH) | worker,
            Ordering::AcqRel, Ordering::Acquire).is_ok()
    }
    pub(super) fn owns(&self, tid: i32) -> bool {
        Self::worker(tid) == Some(self.snapshot() & !EPOCH)
    }
    pub(super) fn release(&self, tid: i32) -> bool {
        let Some(worker) = Self::worker(tid) else { return false; };
        let state = self.snapshot();
        state & !EPOCH == worker && self.0.compare_exchange(state, (state & EPOCH) | u64::from(IDLE),
            Ordering::AcqRel, Ordering::Acquire).is_ok()
    }
    pub(super) fn close(&self) -> bool {
        self.0.fetch_and(EPOCH, Ordering::AcqRel) as u32 <= IDLE
    }
}
