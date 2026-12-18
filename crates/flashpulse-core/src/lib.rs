//! `flashpulse-core`: Pure-Rust core logic, invariants, and OS trait seams
//! for FlashPulse Drive.
//!
//! This crate intentionally has zero Tauri, AppKit, or GUI dependencies so that
//! unit tests, `proptest` property tests, Miri (`cargo +nightly miri test`),
//! and Kani (`cargo kani`) can execute deterministically on both macOS and Linux.

pub mod aligned_buffer;
pub mod approval_fsm;
pub mod carving;
pub mod os_traits;
pub mod path_guard;
pub mod privacy;
pub mod sd_intel;
pub mod telemetry_math;
pub mod validation;
pub mod worker_fsm;

pub use aligned_buffer::AlignedBuffer;
pub use worker_fsm::{evaluate_thermal_action, ThermalAction, WorkerCoordinator};
