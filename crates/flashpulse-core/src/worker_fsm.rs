//! Formal single-writer worker lifecycle state machine and thermal safety evaluator.

#[cfg(loom)]
use loom::sync::atomic::{AtomicBool, Ordering};
#[cfg(loom)]
use loom::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};
#[cfg(not(loom))]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(not(loom))]
use std::sync::{Arc, Mutex};

#[derive(Debug, Default)]
struct WorkerState {
    active_run_id: u64,
    is_active: bool,
}

impl WorkerState {
    fn start(&mut self) -> Result<u64, &'static str> {
        let id = self
            .active_run_id
            .checked_add(1)
            .ok_or("Worker run IDs exhausted")?;
        self.active_run_id = id;
        self.is_active = true;
        Ok(id)
    }

    fn stop_requested_for(&self) -> Option<u64> {
        self.is_active.then_some(self.active_run_id)
    }

    fn finish(&mut self, id: u64) -> bool {
        if self.stop_requested_for() != Some(id) {
            return false;
        }
        self.is_active = false;
        true
    }
}

#[derive(Debug, Default)]
struct WorkerSlot {
    lifecycle: WorkerState,
    active_token: Option<Arc<AtomicBool>>,
}

/// Thread-safe single-writer worker coordinator preventing stale background runs
/// from cancelling or clearing the active state of a newer run.
#[derive(Debug)]
pub struct WorkerCoordinator {
    state: Mutex<WorkerSlot>,
}

impl Default for WorkerCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkerCoordinator {
    /// Create an idle `WorkerCoordinator`.
    pub fn new() -> Self {
        Self {
            state: Mutex::new(WorkerSlot::default()),
        }
    }

    /// Atomically cancel any previous run's token, allocate a strictly newer `run_id`,
    /// mark the coordinator active, and return `(run_id, cancel_token)`.
    pub fn start_run(&self) -> Result<(u64, Arc<AtomicBool>), &'static str> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());

        let run_id = guard.lifecycle.start()?;
        if let Some(prev_token) = guard.active_token.take() {
            prev_token.store(true, Ordering::SeqCst);
        }

        let token = Arc::new(AtomicBool::new(false));
        guard.active_token = Some(Arc::clone(&token));

        Ok((run_id, token))
    }

    /// Signal the currently active run (if any) to stop by setting its cancel token.
    pub fn request_stop(&self) {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let (Some(_), Some(token)) = (guard.lifecycle.stop_requested_for(), &guard.active_token)
        {
            token.store(true, Ordering::SeqCst);
        }
    }

    /// Finish the run identified by `run_id`.
    ///
    /// Clears `is_active` and the active token ONLY if `active_run_id == run_id`.
    /// Returns `true` if this call cleared the active run, or `false` if the caller
    /// is stale (a newer run has already superseded it or no run is active).
    pub fn finish_run(&self, run_id: u64) -> bool {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if guard.lifecycle.finish(run_id) {
            guard.active_token = None;
            true
        } else {
            false
        }
    }

    /// Return `true` iff a run is currently active and its ID equals `run_id`.
    pub fn is_current(&self, run_id: u64) -> bool {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.lifecycle.is_active && guard.lifecycle.active_run_id == run_id
    }

    /// Return `true` if any run is currently marked active.
    pub fn is_active(&self) -> bool {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.lifecycle.is_active
    }

    /// Return the most recently assigned `run_id` (`0` if never started).
    pub fn active_run_id(&self) -> u64 {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.lifecycle.active_run_id
    }
}

/// Thermal protection policy action for flash silicon I/O loops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ThermalAction {
    /// Temperature is within safe operating envelope (`< 65.0°C`).
    Normal,
    /// Elevated flash temperature (`65.0°C <= t < 75.0°C`): pace I/O.
    Throttle,
    /// Thermal ceiling reached (`>= 75.0°C`) or non-finite sensor reading: abort I/O.
    Abort,
}

/// Evaluate flash thermal safety policy for a temperature reading in Celsius.
///
/// Non-finite (`NaN`, `+/-inf`) readings conservatively fail closed with [`ThermalAction::Abort`].
pub fn evaluate_thermal_action(temp_c: f64) -> ThermalAction {
    if !temp_c.is_finite() || temp_c >= 75.0 {
        ThermalAction::Abort
    } else if temp_c >= 65.0 {
        ThermalAction::Throttle
    } else {
        ThermalAction::Normal
    }
}

#[cfg(all(test, not(loom)))]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::sync::Barrier;

    #[test]
    fn exhausted_start_preserves_last_worker() {
        let coord = WorkerCoordinator::new();
        coord.state.lock().unwrap().lifecycle.active_run_id = u64::MAX - 1;
        let (id, token) = coord.start_run().unwrap();
        assert_eq!(id, u64::MAX);
        assert!(coord.start_run().is_err());
        assert!(!token.load(Ordering::SeqCst));
        assert!(coord.finish_run(id));
        assert!(coord.start_run().is_err());
        assert!(!coord.is_active());
    }

    #[test]
    fn test_worker_coordinator_single_writer_transitions() {
        let coord = WorkerCoordinator::new();
        assert!(!coord.is_active());
        assert_eq!(coord.active_run_id(), 0);

        let (r1, tok1) = coord.start_run().expect("available run ID");
        assert_eq!(r1, 1);
        assert_eq!(coord.active_run_id(), 1);
        assert!(coord.is_active());
        assert!(coord.is_current(r1));
        assert!(!tok1.load(Ordering::SeqCst));

        // Starting r2 automatically cancels r1
        let (r2, tok2) = coord.start_run().expect("available run ID");
        assert_eq!(r2, 2);
        assert_eq!(coord.active_run_id(), 2);
        assert!(tok1.load(Ordering::SeqCst));
        assert!(!tok2.load(Ordering::SeqCst));
        assert!(!coord.is_current(r1));
        assert!(coord.is_current(r2));

        // Stale r1 cannot finish r2
        assert!(!coord.finish_run(r1));
        assert!(coord.is_active());
        assert!(coord.is_current(r2));

        coord.request_stop();
        assert!(tok2.load(Ordering::SeqCst));

        // Active r2 finishes cleanly
        assert!(coord.finish_run(r2));
        assert!(!coord.is_active());
        assert!(!coord.is_current(r2));
        // Double-finish is a safe no-op
        assert!(!coord.finish_run(r2));
    }

    #[test]
    fn test_deterministic_multithreaded_stale_worker_cannot_clobber() {
        for _ in 0..25 {
            let coord = Arc::new(WorkerCoordinator::new());
            let b_started_1 = Arc::new(Barrier::new(2));
            let b_started_2 = Arc::new(Barrier::new(2));

            let c1 = Arc::clone(&coord);
            let b1_a = Arc::clone(&b_started_1);
            let b1_b = Arc::clone(&b_started_2);
            let t1 = std::thread::spawn(move || {
                let (r1, tok1) = c1.start_run().expect("available run ID");
                b1_a.wait();
                // Wait until thread 2 has started run 2
                b1_b.wait();
                // Run 1 must observe cancellation and fail to clear run 2
                assert!(tok1.load(Ordering::SeqCst));
                assert!(!c1.is_current(r1));
                assert!(!c1.finish_run(r1));
                r1
            });

            // Wait until thread 1 has started run 1
            b_started_1.wait();

            let c2 = Arc::clone(&coord);
            let t2 = std::thread::spawn(move || {
                let (r2, tok2) = c2.start_run().expect("available run ID");
                b_started_2.wait();
                (r2, tok2)
            });

            let r1 = t1.join().expect("worker 1 joined");
            let (r2, tok2) = t2.join().expect("worker 2 joined");

            assert!(r2 > r1);
            // Run 2 must still be active and uncancelled after stale worker 1 exited
            assert!(coord.is_active());
            assert!(coord.is_current(r2));
            assert!(!tok2.load(Ordering::SeqCst));

            assert!(coord.finish_run(r2));
            assert!(!coord.is_active());
        }
    }

    #[test]
    fn test_thermal_action_boundaries_and_non_finite() {
        assert_eq!(evaluate_thermal_action(-10.0), ThermalAction::Normal);
        assert_eq!(evaluate_thermal_action(64.999), ThermalAction::Normal);
        assert_eq!(evaluate_thermal_action(65.0), ThermalAction::Throttle);
        assert_eq!(evaluate_thermal_action(74.999), ThermalAction::Throttle);
        assert_eq!(evaluate_thermal_action(75.0), ThermalAction::Abort);
        assert_eq!(evaluate_thermal_action(105.0), ThermalAction::Abort);

        // Non-finite sensor values conservatively abort
        assert_eq!(evaluate_thermal_action(f64::NAN), ThermalAction::Abort);
        assert_eq!(evaluate_thermal_action(f64::INFINITY), ThermalAction::Abort);
        assert_eq!(
            evaluate_thermal_action(f64::NEG_INFINITY),
            ThermalAction::Abort
        );
    }

    proptest! {
        #[test]
        fn prop_thermal_action_monotonicity(t1 in -100.0f64..200.0, t2 in -100.0f64..200.0) {
            let (lo, hi) = if t1 <= t2 { (t1, t2) } else { (t2, t1) };
            let a_lo = evaluate_thermal_action(lo);
            let a_hi = evaluate_thermal_action(hi);
            prop_assert!(a_lo <= a_hi);

            if hi >= 75.0 {
                prop_assert_eq!(a_hi, ThermalAction::Abort);
            } else if hi >= 65.0 {
                prop_assert_eq!(a_hi, ThermalAction::Throttle);
            } else {
                prop_assert_eq!(a_hi, ThermalAction::Normal);
            }
        }
    }
}

#[cfg(all(test, loom))]
mod loom_tests {
    use super::*;

    #[test]
    fn loom_concurrent_start_and_stale_finish() {
        loom::model(|| {
            let coord = Arc::new(WorkerCoordinator::new());
            let c1 = Arc::clone(&coord);

            let t1 = loom::thread::spawn(move || {
                let (r1, tok1) = c1.start_run().expect("run 1 available");
                let _ = c1.is_current(r1);
                (r1, tok1)
            });

            let (r2, tok2) = coord.start_run().expect("run 2 available");
            let (r1, tok1) = t1.join().expect("thread 1 joined");

            assert_ne!(r1, r2);
            let (older_id, older_tok, newer_id, newer_tok) = if r1 < r2 {
                (r1, tok1, r2, tok2)
            } else {
                (r2, tok2, r1, tok1)
            };

            assert!(older_tok.load(Ordering::SeqCst));
            assert!(!newer_tok.load(Ordering::SeqCst));
            assert!(!coord.is_current(older_id));
            assert!(coord.is_current(newer_id));
            assert!(!coord.finish_run(older_id));
            assert!(coord.is_active());
            assert!(coord.is_current(newer_id));
            assert!(coord.finish_run(newer_id));
            assert!(!coord.is_active());
        });
    }

    #[test]
    fn loom_concurrent_finish_and_request_stop() {
        loom::model(|| {
            let coord = Arc::new(WorkerCoordinator::new());
            let (r1, tok1) = coord.start_run().expect("run 1 available");
            let c1 = Arc::clone(&coord);

            let t1 = loom::thread::spawn(move || {
                c1.request_stop();
            });

            let finished = coord.finish_run(r1);
            t1.join().expect("thread 1 joined");

            assert!(finished);
            assert!(!coord.is_active());
            assert!(!coord.is_current(r1));
            assert!(!coord.finish_run(r1));
            // token may or may not be observed cancelled depending on ordering; active run is cleanly finished
            let _ = tok1.load(Ordering::SeqCst);
        });
    }
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(4)]
fn worker_lifecycle_transitions() {
    let last: u64 = kani::any();
    let active: bool = kani::any();
    let mut state = WorkerState {
        active_run_id: last,
        is_active: active,
    };
    match state.start() {
        Ok(id) => {
            assert!(id > last);
            assert!(state.stop_requested_for() == Some(id));
            let stale: u64 = kani::any();
            kani::assume(stale < id);
            assert!(!state.finish(stale));
            assert!(state.stop_requested_for() == Some(id));
            assert!(state.finish(id));
            assert!(state.stop_requested_for() == None);
            assert!(state.start().ok() == id.checked_add(1));
        }
        Err(_) => {
            assert!(last == u64::MAX);
            assert!(state.is_active == active);
            assert!(state.active_run_id == last);
        }
    }
}
