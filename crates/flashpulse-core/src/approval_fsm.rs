//! Pure, deterministic destructive-format approval FSM, ordered runner protocol,
//! and bounds-safe block index math.
//!
//! Uses a single generic single-use verification routine (`consume_approval_generic`)
//! shared by both production callers and `#[cfg(kani)]` bounded model checking proofs so
//! there is zero drift between verified model code and shipped runtime behavior.

/// Maximum lifetime of a single-use formatting approval token (seconds).
pub const APPROVAL_TTL_SECS: u64 = 60;

/// Verified block-media identity captured at approval time and re-checked before writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaIdentity {
    pub device: String,
    pub size: u64,
    pub media_uuid: Option<String>,
}

/// Typed approval verification verdict error shared across symbolic proofs and production wrappers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalConsumeError<E = ()> {
    MissingApproval,
    TokenMismatch,
    OperationMismatch,
    ScopeMismatch,
    Expired,
    MediaIdentityMismatch,
    IdentityLookup(E),
}

/// Single-use approval record parameterized by token, operation, scope, and media-identity types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApprovalRecord<T, O, S, M> {
    pub token: T,
    pub operation: O,
    pub scope: S,
    pub media: M,
}

/// Type alias used by the Tauri desktop backend (`String` token/operation, typed scope, `MediaIdentity`).
pub type ApprovalTicket<S> = ApprovalRecord<String, String, S, MediaIdentity>;

/// Single source-of-truth single-use approval verifier.
///
/// Unconditionally consumes `*slot` via `slot.take()` before validating any field so a
/// rejected attempt (wrong token, expired TTL, wrong scope, or swapped media) can never
/// leave the ticket active for replay.
pub fn consume_approval_generic<T, O, S, M, E>(
    slot: &mut Option<ApprovalRecord<T, O, S, M>>,
    token: &T,
    operation: &O,
    scope: &S,
    elapsed_secs: u64,
    ttl_secs: u64,
    identity: impl FnOnce() -> Result<M, E>,
) -> Result<M, ApprovalConsumeError<E>>
where
    T: PartialEq,
    O: PartialEq,
    S: PartialEq,
    M: PartialEq,
{
    let approval = slot.take().ok_or(ApprovalConsumeError::MissingApproval)?;
    if approval.token != *token {
        return Err(ApprovalConsumeError::TokenMismatch);
    }
    if approval.operation != *operation {
        return Err(ApprovalConsumeError::OperationMismatch);
    }
    if approval.scope != *scope {
        return Err(ApprovalConsumeError::ScopeMismatch);
    }
    if elapsed_secs >= ttl_secs {
        return Err(ApprovalConsumeError::Expired);
    }
    let live_identity = identity().map_err(ApprovalConsumeError::IdentityLookup)?;
    if approval.media != live_identity {
        return Err(ApprovalConsumeError::MediaIdentityMismatch);
    }
    Ok(approval.media)
}

/// Consume a rich application-level approval ticket once, rejecting replay, expiry (`>= 60s`),
/// scope drift, or live media identity change.
pub fn consume_approval_ticket<S: PartialEq>(
    slot: &mut Option<ApprovalTicket<S>>,
    token: &str,
    operation: &str,
    scope: &S,
    elapsed_secs: u64,
    identity: impl FnOnce() -> Result<MediaIdentity, String>,
) -> Result<MediaIdentity, String> {
    let token_owned = token.to_owned();
    let op_owned = operation.to_owned();
    match consume_approval_generic(
        slot,
        &token_owned,
        &op_owned,
        scope,
        elapsed_secs,
        APPROVAL_TTL_SECS,
        identity,
    ) {
        Ok(media) => Ok(media),
        Err(ApprovalConsumeError::MissingApproval) => Err("Confirmation required".into()),
        Err(ApprovalConsumeError::IdentityLookup(err)) => Err(err),
        Err(_) => Err("Approval expired or target or scope changed".into()),
    }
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

    #[derive(Clone, Copy, PartialEq, Eq)]
    struct CopyMediaIdentity {
        device_id: u32,
        size: u64,
        uuid_hash: u64,
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn proof_approval_single_use_ttl_and_scope_binding() {
        let initial_media = CopyMediaIdentity {
            device_id: kani::any(),
            size: kani::any(),
            uuid_hash: kani::any(),
        };
        let initial_token: u128 = kani::any();
        let initial_op: u8 = kani::any();
        let initial_scope: u64 = kani::any();

        let mut slot = Some(ApprovalRecord {
            token: initial_token,
            operation: initial_op,
            scope: initial_scope,
            media: initial_media,
        });

        let token: u128 = kani::any();
        let operation: u8 = kani::any();
        let scope: u64 = kani::any();
        let elapsed_secs: u64 = kani::any();
        let live_media = CopyMediaIdentity {
            device_id: kani::any(),
            size: kani::any(),
            uuid_hash: kani::any(),
        };

        let res = consume_approval_generic::<u128, u8, u64, CopyMediaIdentity, ()>(
            &mut slot,
            &token,
            &operation,
            &scope,
            elapsed_secs,
            APPROVAL_TTL_SECS,
            || Ok(live_media),
        );

        // Single-use invariant: slot is unconditionally empty after any consumption attempt.
        assert!(slot.is_none());

        // Second attempt must ALWAYS fail with MissingApproval (no replay).
        let replay = consume_approval_generic::<u128, u8, u64, CopyMediaIdentity, ()>(
            &mut slot,
            &initial_token,
            &initial_op,
            &initial_scope,
            0,
            APPROVAL_TTL_SECS,
            || Ok(initial_media),
        );
        assert_eq!(replay, Err(ApprovalConsumeError::MissingApproval));

        let matches_all = token == initial_token
            && operation == initial_op
            && scope == initial_scope
            && elapsed_secs < APPROVAL_TTL_SECS
            && live_media == initial_media;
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

#[cfg(all(test, not(loom)))]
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

        // Valid happy path consumes ticket once and blocks replay
        let mut ok_slot = Some(ApprovalTicket {
            token: "tok".into(),
            operation: "format".into(),
            scope: 64u32,
            media: media.clone(),
        });
        assert_eq!(
            consume_approval_ticket(&mut ok_slot, "tok", "format", &64u32, 59, || Ok(
                media.clone()
            )),
            Ok(media.clone())
        );
        assert!(ok_slot.is_none());
        assert!(
            consume_approval_ticket(&mut ok_slot, "tok", "format", &64u32, 0, || Ok(
                media.clone()
            ))
            .is_err()
        );

        // Wrong token, operation, scope, expired TTL (>=60), and media swap all reject + burn slot
        let mut wrong_tok = Some(ApprovalRecord {
            token: 1u8,
            operation: 2u8,
            scope: 3u8,
            media: 4u8,
        });
        assert_eq!(
            consume_approval_generic::<u8, u8, u8, u8, ()>(
                &mut wrong_tok,
                &9,
                &2,
                &3,
                0,
                60,
                || Ok(4)
            ),
            Err(ApprovalConsumeError::TokenMismatch)
        );
        let mut wrong_op = Some(ApprovalRecord {
            token: 1u8,
            operation: 2u8,
            scope: 3u8,
            media: 4u8,
        });
        assert_eq!(
            consume_approval_generic::<u8, u8, u8, u8, ()>(
                &mut wrong_op,
                &1,
                &9,
                &3,
                0,
                60,
                || Ok(4)
            ),
            Err(ApprovalConsumeError::OperationMismatch)
        );
        let mut wrong_scope = Some(ApprovalRecord {
            token: 1u8,
            operation: 2u8,
            scope: 3u8,
            media: 4u8,
        });
        assert_eq!(
            consume_approval_generic::<u8, u8, u8, u8, ()>(
                &mut wrong_scope,
                &1,
                &2,
                &9,
                0,
                60,
                || Ok(4)
            ),
            Err(ApprovalConsumeError::ScopeMismatch)
        );
        let mut wrong_media = Some(ApprovalRecord {
            token: 1u8,
            operation: 2u8,
            scope: 3u8,
            media: 4u8,
        });
        assert_eq!(
            consume_approval_generic::<u8, u8, u8, u8, ()>(
                &mut wrong_media,
                &1,
                &2,
                &3,
                0,
                60,
                || Ok(9)
            ),
            Err(ApprovalConsumeError::MediaIdentityMismatch)
        );

        let mut expired_slot = Some(ApprovalTicket {
            token: "tok".into(),
            operation: "format".into(),
            scope: 64u32,
            media: media.clone(),
        });
        assert!(
            consume_approval_ticket(&mut expired_slot, "tok", "format", &64u32, 60, || Ok(
                media.clone()
            ))
            .is_err()
        );
        assert!(expired_slot.is_none());
    }

    #[test]
    fn test_guarded_format_strict_order_and_fail_closed() {
        use std::cell::RefCell;

        struct TraceRunner {
            fail_at: &'static str,
            steps: RefCell<Vec<&'static str>>,
        }
        impl FormatRunner<&'static str> for TraceRunner {
            fn revalidate(&self) -> Result<(), &'static str> {
                let count = self
                    .steps
                    .borrow()
                    .iter()
                    .filter(|&&s| s == "reval")
                    .count()
                    + 1;
                self.steps.borrow_mut().push("reval");
                if (count == 1 && self.fail_at == "reval1")
                    || (count == 2 && self.fail_at == "reval2")
                    || (count == 3 && self.fail_at == "reval3")
                {
                    Err("reval_fail")
                } else {
                    Ok(())
                }
            }
            fn authorize(&self, _args: &[&str]) -> Result<(), &'static str> {
                self.steps.borrow_mut().push("auth");
                if self.fail_at == "auth" {
                    Err("auth_fail")
                } else {
                    Ok(())
                }
            }
            fn unmount(&self) -> Result<(), &'static str> {
                self.steps.borrow_mut().push("unmount");
                if self.fail_at == "unmount" {
                    Err("unmount_fail")
                } else {
                    Ok(())
                }
            }
            fn write(&self, _args: &[&str]) -> Result<(), &'static str> {
                self.steps.borrow_mut().push("write");
                Ok(())
            }
        }

        let ok_runner = TraceRunner {
            fail_at: "",
            steps: RefCell::new(Vec::new()),
        };
        assert_eq!(guarded_format(&ok_runner, &[]), Ok(()));
        assert_eq!(
            *ok_runner.steps.borrow(),
            vec!["reval", "auth", "reval", "unmount", "reval", "write"]
        );

        for stage in ["reval1", "auth", "reval2", "unmount", "reval3"] {
            let runner = TraceRunner {
                fail_at: stage,
                steps: RefCell::new(Vec::new()),
            };
            assert!(guarded_format(&runner, &[]).is_err());
            assert!(!runner.steps.borrow().contains(&"write"));
        }
    }

    proptest! {
        #[test]
        fn prop_sample_block_index_in_bounds(sample in any::<u64>(), blocks in any::<u64>()) {
            match sample_block_index(sample, blocks) {
                None => prop_assert_eq!(blocks, 0),
                Some(idx) => prop_assert!(idx < blocks),
            }
        }

        #[test]
        fn prop_approval_generic_single_use(
            t1 in any::<u128>(),
            t2 in any::<u128>(),
            elapsed in 0u64..120,
            s1 in any::<u64>(),
            s2 in any::<u64>(),
        ) {
            let mut slot = Some(ApprovalRecord {
                token: t1,
                operation: 1u8,
                scope: s1,
                media: 99u64,
            });
            let ok = consume_approval_generic::<u128, u8, u64, u64, ()>(
                &mut slot,
                &t2,
                &1u8,
                &s2,
                elapsed,
                APPROVAL_TTL_SECS,
                || Ok(99u64),
            ).is_ok();
            prop_assert!(slot.is_none());
            prop_assert_eq!(ok, t1 == t2 && s1 == s2 && elapsed < APPROVAL_TTL_SECS);
        }
    }
}

#[cfg(all(test, loom))]
mod loom_tests {
    use super::*;

    #[test]
    fn loom_single_use_approval_slot_concurrent_race() {
        loom::model(|| {
            let slot = loom::sync::Arc::new(loom::sync::Mutex::new(Some(ApprovalRecord {
                token: 42u128,
                operation: 1u8,
                scope: 64u64,
                media: 7u64,
            })));
            let slot_t1 = loom::sync::Arc::clone(&slot);

            let t1 = loom::thread::spawn(move || {
                let mut guard = slot_t1.lock().expect("slot lock");
                consume_approval_generic(
                    &mut guard,
                    &42u128,
                    &1u8,
                    &64u64,
                    10,
                    APPROVAL_TTL_SECS,
                    || Ok::<u64, ()>(7u64),
                )
            });

            let r_main = {
                let mut guard = slot.lock().expect("slot lock");
                consume_approval_generic(
                    &mut guard,
                    &42u128,
                    &1u8,
                    &64u64,
                    10,
                    APPROVAL_TTL_SECS,
                    || Ok::<u64, ()>(7u64),
                )
            };
            let r_thread = t1.join().expect("thread 1 joined");

            let ok_count = usize::from(r_main.is_ok()) + usize::from(r_thread.is_ok());
            assert_eq!(ok_count, 1);
            if r_main.is_ok() {
                assert_eq!(r_main, Ok(7));
                assert_eq!(r_thread, Err(ApprovalConsumeError::MissingApproval));
            } else {
                assert_eq!(r_thread, Ok(7));
                assert_eq!(r_main, Err(ApprovalConsumeError::MissingApproval));
            }
            assert!(slot.lock().expect("slot lock").is_none());
        });
    }
}
