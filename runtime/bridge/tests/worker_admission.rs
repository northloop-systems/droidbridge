// Exercise the exact guest admission gate independently of the signed integration.
mod guest_gate {
    include!("../src/general_guest/threads/admission.rs");
}
use guest_gate::Admission;
use std::sync::{Arc, Barrier};

#[test]
fn stale_claim_cannot_cross_native_call_epoch() {
    let gate = Admission::new();
    let closed = gate.snapshot();
    assert!(!gate.claim(closed, 7));
    assert!(gate.begin(true));
    let old = gate.snapshot();
    assert!(gate.close());
    assert!(!gate.claim(old, 7));
    assert!(gate.begin(true));
    assert!(!gate.claim(old, 7));
    assert!(gate.claim(gate.snapshot(), 7));
    assert!(gate.owns(7));
    assert!(gate.release(7));
    assert!(gate.close());
    assert!(gate.begin(false));
    assert!(!gate.claim(gate.snapshot(), 7));
    assert!(gate.close());
}

#[test]
fn close_and_claim_have_one_linearization_order() {
    for _ in 0..256 {
        let gate = Arc::new(Admission::new());
        assert!(gate.begin(true));
        let old = gate.snapshot();
        let barrier = Arc::new(Barrier::new(2));
        let worker_gate = Arc::clone(&gate);
        let worker_barrier = Arc::clone(&barrier);
        let worker = std::thread::spawn(move || {
            worker_barrier.wait();
            worker_gate.claim(old, 7)
        });
        barrier.wait();
        let clean_close = gate.close();
        assert_ne!(clean_close, worker.join().unwrap());
        assert!(!gate.owns(7));
        assert!(!gate.release(7));
        assert!(gate.begin(true));
        assert!(!gate.claim(old, 7));
        assert!(gate.close());
    }
}
