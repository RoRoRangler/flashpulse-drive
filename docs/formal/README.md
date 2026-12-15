# Async Formal Protocol Models (TLA+)

While [Kani](../../crates/flashpulse-core/Cargo.toml) proves bounded safety inside pure Rust functions and **Loom** exhaustively checks intra-process lock/atomic interleavings, **TLA+** models the *asynchronous system-level protocol* spanning three concurrent actors:

1. **UI / Confirmation Client**: requests a single-use approval ticket bound to `(scope, media_uuid, issued_at)`.
2. **Backend (`APPROVAL` Mutex + `WorkerCoordinator` + `guarded_format`)**: consumes the ticket once via `slot.take()`, enforces the 60s TTL, assigns a monotonic `run_id`, and executes `Reval1 -> Authorize -> Reval2 -> Unmount -> Reval3 -> Write`.
3. **OS Hot-Plug & Replay Adversary**: asynchronously swaps removable cards (`HotPlugSwap`), remaps device nodes to internal boot media (`HotPlugInternalRemap`), disconnects media (`HotPlugDisconnect`), advances the monotonic clock (`TickClock`), and replays consumed tokens (`ReplayUsedToken`).

## Model Files

- [FormatProtocol.tla](./FormatProtocol.tla): Plus/minus state-machine specification of `RequestApproval`, `StartFormat`, `ReplayUsedToken`, the ordered `guarded_format` stages, `WorkerCoordinator` run superseding, and OS hot-plug events.
- [FormatProtocol.cfg](./FormatProtocol.cfg): Finite TLC configuration (`ApprovalTTL = 2`, `MaxTime = 4`, `MaxRuns = 2`) checking:
  - `TypeOK`
  - `NoWrongMediaFormatted`: only `<<"TargetRemovable", 1>>` can ever enter `formattedMedia` (never `InternalBoot`, `SwappedRemovable`, or `Absent`)
  - `NoTokenReplay`: no consumed approval token can ever authorize a second run
  - `NoWriteWithoutConsumedApproval`: `Writing` implies active ownership, matching `run_id`, and validated target identity
  - `SingleActiveWriter`: no stale worker can advance or clear a newer run

## Running TLC Locally

Install the TLA+ Toolbox (`tla2tools.jar`, requires Java) and run:

```bash
java -XX:+UseParallelGC -cp /path/to/tla2tools.jar tlc2.TLC \
  -config docs/formal/FormatProtocol.cfg \
  docs/formal/FormatProtocol.tla
```

## Honest Boundary Assumption

Notice `HotPlugSwap`, `HotPlugInternalRemap`, and `HotPlugDisconnect` are guarded by `workerPhase \notin {"Unmounted", "Reval3", "Writing"}` to reflect the assumption that exclusive unmount/device locking holds immediately before `mkfs`/`diskutil` writes. Physically yanking a USB reader or hot-swapping hardware between `StepReval3` and the OS child process's `open(2)` syscall remains an irreducible OS-kernel boundary outside userspace atomic control — which is why FlashPulse revalidates live identity three separate times (`StepReval1`, `StepReval2`, `StepReval3`) right up to the final write handoff.
