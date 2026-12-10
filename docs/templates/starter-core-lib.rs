//! Starter template for a formally verifiable Pure Core Rust crate.
//!
//! Design rules demonstrated here:
//! 1. Zero GUI, async, or OS-framework dependencies in the core crate.
//! 2. Zero-allocation verdict cores (`&[u8]`, `Copy` structs/enums) for fast Kani CBMC proofs.
//! 3. Rich `String`-error wrappers called by the thin OS/UI shell.
//! 4. OS trait seam (`TargetRunner`) enabling deterministic fault injection and symbolic proofs.

use core::cell::Cell;

/// Maximum lifetime of a single-use destructive approval token (seconds).
pub const APPROVAL_TTL_SECS: u64 = 60;

/// Compact `Copy` error enum returned by the zero-alloc core (no heap formatting inside Kani).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardError {
    Empty,
    NullByte,
    NotAbsolute,
    ParentTraversal,
    MissingApproval,
    TokenMismatch,
    ScopeMismatch,
    Expired,
}

/// 1. ZERO-ALLOC VERDICT CORE
/// Pure byte-slice check: no `String`, `Vec`, `Regex`, or `format!` allocations.
pub fn check_safe_absolute_bytes(bytes: &[u8]) -> Result<(), GuardError> {
    if bytes.is_empty() {
        return Err(GuardError::Empty);
    }
    if bytes.contains(&0) {
        return Err(GuardError::NullByte);
    }
    if bytes[0] != b'/' {
        return Err(GuardError::NotAbsolute);
    }
    if bytes.split(|b| *b == b'/').any(|seg| seg == b"..") {
        return Err(GuardError::ParentTraversal);
    }
    Ok(())
}

/// 2. RICH WRAPPER FOR THE IMPERATIVE SHELL
/// Calls the zero-alloc core and formats human-readable errors for logs/UI.
pub fn validate_safe_absolute_path(path: &str) -> Result<(), String> {
    match check_safe_absolute_bytes(path.as_bytes()) {
        Ok(()) => Ok(()),
        Err(GuardError::Empty) => Err("Path cannot be empty".into()),
        Err(GuardError::NullByte) => Err("Security Violation: Path contains NUL bytes".into()),
        Err(GuardError::NotAbsolute) => Err("Security Violation: Path must be absolute".into()),
        Err(GuardError::ParentTraversal) => {
            Err("Security Violation: Parent traversal ('..') is forbidden".into())
        }
        Err(_) => Err("Security Violation: Path rejected".into()),
    }
}

/// 3. SINGLE-USE FINITE STATE MACHINE
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApprovalToken {
    pub token: u128,
    pub scope_id: u64,
}

/// Unconditionally calls `slot.take()` FIRST so failed attempts cannot leave a replayable token.
pub fn consume_approval(
    slot: &mut Option<ApprovalToken>,
    presented_token: u128,
    expected_scope_id: u64,
    elapsed_secs: u64,
) -> Result<(), GuardError> {
    let ticket = slot.take().ok_or(GuardError::MissingApproval)?;
    if ticket.token != presented_token {
        return Err(GuardError::TokenMismatch);
    }
    if ticket.scope_id != expected_scope_id {
        return Err(GuardError::ScopeMismatch);
    }
    if elapsed_secs >= APPROVAL_TTL_SECS {
        return Err(GuardError::Expired);
    }
    Ok(())
}

/// 4. OS TRAIT SEAM FOR ORDERED PRECONDITIONS
pub trait TargetRunner<E> {
    fn revalidate(&self) -> Result<(), E>;
    fn execute(&self) -> Result<(), E>;
}

pub fn guarded_execute<E, R: TargetRunner<E>>(runner: &R) -> Result<(), E> {
    runner.revalidate()?;
    runner.execute()
}

/// 5. KANI BOUNDED MODEL CHECKING PROOFS
/// Run via: `cargo kani -p my-core --output-format=terse`
#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    #[kani::unwind(10)]
    fn proof_safe_absolute_bytes_invariants() {
        let bytes: [u8; 8] = kani::any();
        if check_safe_absolute_bytes(&bytes).is_ok() {
            assert_eq!(bytes[0], b'/');
            assert!(!bytes.contains(&0));
            assert!(!bytes.split(|b| *b == b'/').any(|seg| seg == b".."));
        }
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn proof_single_use_approval_no_replay() {
        let initial = ApprovalToken {
            token: kani::any(),
            scope_id: kani::any(),
        };
        let mut slot = Some(initial);
        let tok: u128 = kani::any();
        let scope: u64 = kani::any();
        let elapsed: u64 = kani::any();

        let res = consume_approval(&mut slot, tok, scope, elapsed);
        assert!(slot.is_none());

        // Second attempt must ALWAYS fail regardless of inputs.
        assert_eq!(
            consume_approval(&mut slot, initial.token, initial.scope_id, 0),
            Err(GuardError::MissingApproval)
        );
        assert_eq!(
            res.is_ok(),
            tok == initial.token && scope == initial.scope_id && elapsed < APPROVAL_TTL_SECS
        );
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn proof_guarded_execute_blocks_on_failed_revalidation() {
        struct SymbolicRunner {
            allow_reval: bool,
            revalidated: Cell<bool>,
            executed: Cell<bool>,
        }
        impl TargetRunner<()> for SymbolicRunner {
            fn revalidate(&self) -> Result<(), ()> {
                self.revalidated.set(true);
                if self.allow_reval { Ok(()) } else { Err(()) }
            }
            fn execute(&self) -> Result<(), ()> {
                assert!(self.revalidated.get());
                self.executed.set(true);
                Ok(())
            }
        }

        let runner = SymbolicRunner {
            allow_reval: kani::any(),
            revalidated: Cell::new(false),
            executed: Cell::new(false),
        };
        let ok = guarded_execute(&runner).is_ok();
        assert_eq!(ok, runner.allow_reval);
        assert_eq!(runner.executed.get(), runner.allow_reval);
    }
}

/// 6. UNIT + PROPTEST FUZZING (Also runs under `cargo +nightly miri test`)
#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn test_basic_path_checks() {
        assert!(validate_safe_absolute_path("/Volumes/WORK/file.bin").is_ok());
        assert!(validate_safe_absolute_path("relative/path").is_err());
        assert!(validate_safe_absolute_path("/Volumes/../etc").is_err());
    }

    proptest! {
        #[test]
        fn prop_arbitrary_paths_never_panic(raw in ".*") {
            let res = check_safe_absolute_bytes(raw.as_bytes());
            let should_reject = raw.is_empty()
                || raw.contains('\0')
                || !raw.starts_with('/')
                || raw.split('/').any(|s| s == "..");
            prop_assert_eq!(res.is_err(), should_reject);
        }
    }
}
