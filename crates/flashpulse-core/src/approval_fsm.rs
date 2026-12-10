//! Pure, deterministic destructive-format approval FSM, ordered runner protocol,
//! and bounds-safe block index math.
//!
//! Separated from Tauri IPC and macOS `diskutil`/`newfs_exfat` invocations so single-use
//! non-replay, TTL expiration, scope/UUID binding, and strict revalidate-before-write
//! ordering can be proven directly with `#[cfg(kani)]` and fault-injection tests.

/// Maximum lifetime of a single-use formatting approval token (seconds).
pub const APPROVAL_TTL_SECS: u64 = 60;

/// Verified block-media identity captured at approval time and re-checked before writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaIdentity {
    pub device: String,
    pub size: u64,
    pub media_uuid: Option<String>,
}

/// Copyable zero-allocation verdict error for symbolic proof checking of approval consumption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalError {
    MissingApproval,
    TokenMismatch,
    OperationMismatch,
    ScopeMismatch,
    Expired,
    MediaIdentityMismatch,
}

/// Zero-allocation approval record used inside Kani bounded model checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApprovalCore {
    pub token: u128,
    pub operation_id: u8,
    pub scope_hash: u64,
    pub size: u64,
    pub uuid_hash: u64,
    pub has_uuid: bool,
}

/// Zero-allocation single-use approval verifier.
///
/// Unconditionally consumes `*slot` via `slot.take()` before validating fields so a
/// rejected attempt (wrong token, expired TTL, wrong scope, or swapped media) can never
/// leave the ticket active for replay.
#[allow(clippy::too_many_arguments)]
pub fn consume_approval_core(
    slot: &mut Option<ApprovalCore>,
    token: u128,
    operation_id: u8,
    scope_hash: u64,
    elapsed_secs: u64,
    ttl_secs: u64,
    actual_size: u64,
    actual_uuid_hash: u64,
    actual_has_uuid: bool,
) -> Result<ApprovalCore, ApprovalError> {
    let approval = slot.take().ok_or(ApprovalError::MissingApproval)?;
    if approval.token != token {
        return Err(ApprovalError::TokenMismatch);
    }
    if approval.operation_id != operation_id {
        return Err(ApprovalError::OperationMismatch);
    }
    if approval.scope_hash != scope_hash {
        return Err(ApprovalError::ScopeMismatch);
    }
    if elapsed_secs >= ttl_secs {
        return Err(ApprovalError::Expired);
    }
    if approval.size != actual_size
        || approval.has_uuid != actual_has_uuid
        || (approval.has_uuid && approval.uuid_hash != actual_uuid_hash)
    {
        return Err(ApprovalError::MediaIdentityMismatch);
    }
    Ok(approval)
}

/// Rich application-level approval ticket bound to operation, JSON/typed scope, and media identity.
pub struct ApprovalTicket<S> {
    pub token: String,
    pub operation: String,
    pub scope: S,
    pub media: MediaIdentity,
}

/// Consume a rich approval ticket once, rejecting replay, expiry (`>= 60s`), scope drift,
/// or live media identity change.
pub fn consume_approval_ticket<S: PartialEq>(
    slot: &mut Option<ApprovalTicket<S>>,
    token: &str,
    operation: &str,
    scope: &S,
    elapsed_secs: u64,
    identity: impl FnOnce() -> Result<MediaIdentity, String>,
) -> Result<MediaIdentity, String> {
    let approval = slot.take().ok_or("Confirmation required")?;
    if approval.token != token
        || approval.operation != operation
        || &approval.scope != scope
        || elapsed_secs >= APPROVAL_TTL_SECS
        || approval.media != identity()?
    {
        return Err("Approval expired or target or scope changed".into());
    }
    Ok(approval.media)
}

/// Ordered 4-step runner contract for guarded destructive formatting.
pub trait FormatRunner<E = String> {
    fn revalidate(&self) -> Result<(), E>;
    fn authorize(&self, args: &[&str]) -> Result<(), E>;
    fn unmount(&self) -> Result<(), E>;
    fn write(&self, args: &[&str]) -> Result<(), E>;
}

/// Execute destructive formatting strictly in the fail-closed sequence:
/// `revalidate -> authorize -> revalidate -> unmount -> revalidate -> write`.
/// Any intermediate error aborts immediately without invoking `write`.
pub fn guarded_format<E, R: FormatRunner<E>>(runner: &R, args: &[&str]) -> Result<(), E> {
    runner.revalidate()?;
    runner.authorize(args)?;
    runner.revalidate()?;
    runner.unmount()?;
    runner.revalidate()?;
    runner.write(args)
}

/// Total, panic-free cluster/block probe index calculation.
/// Returns `None` when `blocks == 0` instead of panicking on remainder-by-zero.
#[inline]
pub fn sample_block_index(sample: u64, blocks: u64) -> Option<u64> {
    if blocks == 0 {
        None
    } else {
        Some(sample % blocks)
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;
    use core::cell::Cell;

    #[kani::proof]
    #[kani::unwind(4)]
    fn proof_approval_single_use_ttl_and_scope_binding() {
        let initial = ApprovalCore {
            token: kani::any(),
            operation_id: kani::any(),
            scope_hash: kani::any(),
            size: kani::any(),
            uuid_hash: kani::any(),
            has_uuid: kani::any(),
        };
        let mut slot = Some(initial);

        let token: u128 = kani::any();
        let operation_id: u8 = kani::any();
        let scope_hash: u64 = kani::any();
        let elapsed_secs: u64 = kani::any();
        let actual_size: u64 = kani::any();
        let actual_uuid_hash: u64 = kani::any();
        let actual_has_uuid: bool = kani::any();

        let res = consume_approval_core(
            &mut slot,
            token,
            operation_id,
            scope_hash,
            elapsed_secs,
            APPROVAL_TTL_SECS,
            actual_size,
            actual_uuid_hash,
            actual_has_uuid,
        );

        // Single-use invariant: slot is unconditionally empty after any consumption attempt.
        assert!(slot.is_none());

        // Second attempt must ALWAYS fail with MissingApproval (no replay).
        let replay = consume_approval_core(
            &mut slot,
            initial.token,
            initial.operation_id,
            initial.scope_hash,
            0,
            APPROVAL_TTL_SECS,
            initial.size,
            initial.uuid_hash,
            initial.has_uuid,
        );
        assert_eq!(replay, Err(ApprovalError::MissingApproval));

        let matches_all = token == initial.token
            && operation_id == initial.operation_id
            && scope_hash == initial.scope_hash
            && elapsed_secs < APPROVAL_TTL_SECS
            && actual_size == initial.size
            && actual_has_uuid == initial.has_uuid
            && (!initial.has_uuid || actual_uuid_hash == initial.uuid_hash);

        assert_eq!(res.is_ok(), matches_all);
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn proof_guarded_format_enforces_strict_preconditions() {
        struct SymbolicRunner {
            allow_reval_1: bool,
            allow_auth: bool,
            allow_reval_2: bool,
            allow_unmount: bool,
            allow_reval_3: bool,
            reval_count: Cell<u8>,
            auth_ok: Cell<bool>,
            unmount_ok: Cell<bool>,
            wrote: Cell<bool>,
        }

        impl FormatRunner<()> for SymbolicRunner {
            fn revalidate(&self) -> Result<(), ()> {
                let n = self.reval_count.get() + 1;
                self.reval_count.set(n);
                let ok = match n {
                    1 => self.allow_reval_1,
                    2 => self.allow_reval_2,
                    _ => self.allow_reval_3,
                };
                if ok {
                    Ok(())
                } else {
                    Err(())
                }
            }

            fn authorize(&self, _args: &[&str]) -> Result<(), ()> {
                if self.allow_auth {
                    self.auth_ok.set(true);
                    Ok(())
                } else {
                    Err(())
                }
            }

            fn unmount(&self) -> Result<(), ()> {
                if self.allow_unmount {
                    self.unmount_ok.set(true);
                    Ok(())
                } else {
                    Err(())
                }
            }

            fn write(&self, _args: &[&str]) -> Result<(), ()> {
                assert_eq!(self.reval_count.get(), 3);
                assert!(self.auth_ok.get());
                assert!(self.unmount_ok.get());
                self.wrote.set(true);
                Ok(())
            }
        }

        let r1 = kani::any();
        let auth = kani::any();
        let r2 = kani::any();
        let unm = kani::any();
        let r3 = kani::any();
        let runner = SymbolicRunner {
            allow_reval_1: r1,
            allow_auth: auth,
            allow_reval_2: r2,
            allow_unmount: unm,
            allow_reval_3: r3,
            reval_count: Cell::new(0),
            auth_ok: Cell::new(false),
            unmount_ok: Cell::new(false),
            wrote: Cell::new(false),
        };

        let res = guarded_format(&runner, &[]);
        let all_ok = r1 && auth && r2 && unm && r3;
        assert_eq!(res.is_ok(), all_ok);
        assert_eq!(runner.wrote.get(), all_ok);
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn proof_sample_block_index_never_panics_and_in_bounds() {
        let sample: u64 = kani::any();
        let blocks: u64 = kani::any();
        match sample_block_index(sample, blocks) {
            None => assert_eq!(blocks, 0),
            Some(idx) => {
                assert!(blocks > 0);
                assert!(idx < blocks);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn test_sample_block_index_handles_zero_and_bounds() {
        assert_eq!(sample_block_index(42, 0), None);
        assert_eq!(sample_block_index(1, 1), Some(0));
        assert_eq!(sample_block_index(31337, 2), Some(1));
    }

    #[test]
    fn test_approval_ticket_single_use_and_expiry() {
        let media = MediaIdentity {
            device: "/dev/disk9s1".into(),
            size: 1024,
            media_uuid: Some("UUID-1".into()),
        };
        let mut slot = Some(ApprovalTicket {
            token: "tok".into(),
            operation: "format".into(),
            scope: 64u32,
            media: media.clone(),
        });
        assert!(
            consume_approval_ticket(&mut slot, "tok", "format", &64u32, 60, || Ok(media.clone()))
                .is_err()
        );
        assert!(slot.is_none());
    }

    proptest! {
        #[test]
        fn prop_sample_block_index_in_bounds(sample in any::<u64>(), blocks in any::<u64>()) {
            match sample_block_index(sample, blocks) {
                None => prop_assert_eq!(blocks, 0),
                Some(idx) => prop_assert!(idx < blocks),
            }
        }
    }
}
