# Secure App Playbook: Reusable Architecture & Verification for Future Apps

This playbook distills the engineering principles proven inside FlashPulse Drive into a plain-language, reusable guide for **any** high-assurance application — whether it is a **desktop/CLI/systems tool** talking to local hardware or a **multi-tenant web/edge/cloud app** running Rust/WASM behind HTTP APIs.

It complements:
- [docs/atomic-architecture-blueprint.md](./atomic-architecture-blueprint.md) — module-splitting rules and core Rust primitives
- [docs/formal-methods-guide.md](./formal-methods-guide.md) — deep dive into `Kani`, `Loom`, `Miri`, `TLA+`, `cargo-mutants`, and `cargo-fuzz`
- [docs/templates/](./templates/) — drop-in `deny.toml`, CI workflow, and security checklist starters

---

## 1. Philosophy: Be Quieter First, Then Prove What Remains

> *"The quieter you are, the more you can hear."*

Formal verification gets exponentially cheaper when there is less noise to prove. Before reaching for a model checker, shrink the trusted computing base (TCB):

1. **Ban the sharp edges workspace-wide** — `#![forbid(unsafe_code)]`, `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]`, and `-D warnings` in CI.
2. **Delete unnecessary dependencies** — every removed crate (`regex`, `once_cell`, `chrono`, `walkdir`, `scopeguard`, etc.) removes transitive parser code, advisories, and future maintenance drift.
3. **Replace raw OS/FFI calls with safe wrappers** — e.g., replace raw `unsafe statvfs` calls with `rustix::fs::statvfs`.
4. **Deduplicate policy logic into one pure crate** — when two modules carry separate copies of the same lookup table or guard, they *will* drift.
5. **Keep files cohesive, not ravioli** — split only along real domain or privilege boundaries (pure policy vs. OS/network adapter vs. UI), never to hit an arbitrary tiny line count.

---

## 2. The Same Three-Layer Architecture Across App Types

Whether you build a local disk utility or an online multi-tenant platform, the core security shape is identical: isolate every high-risk decision inside a **pure, I/O-free Rust core** that compiles deterministically everywhere.

| Layer | Desktop / CLI / Systems App | Web / Edge / Multi-Tenant Cloud App (Rust/WASM) |
| :--- | :--- | :--- |
| **1. Pure Policy Core** *(zero UI, zero network, zero disk)* | Path guards, approval token FSM, worker coordinator FSM, boot-disk topology policy, binary/register parsers, redaction boundary | Tenant isolation & HMAC route keys, RBAC/seat authorization, outbound SSRF URL/DNS/redirect policy, lifecycle state machines, request-size & header policy |
| **2. Thin Side-Effect Adapter** *(OS, storage, HTTP)* | `diskutil`/`lsblk`/`findmnt`, `mkfs`/`wipefs`, Keychain, SQLite, syscalls (`O_NOFOLLOW`, `statvfs`) | Edge Worker runtime, Durable Object/DB storage, WebAuthn verification, pinned HTTPS transport, rate-limiter & Turnstile/auth middleware |
| **3. Untrusted Client / UI** *(presentation only)* | Webview/Svelte/React desktop UI calling typed IPC commands | Browser SPA calling authenticated HTTP APIs with strict CSP (`default-src 'none'` where possible) |

**Dependency direction is strictly one-way:** `UI -> Adapter -> Core`. The pure core never imports the framework, runtime, or OS client. That single rule lets you run `Kani`, `Loom`, `Miri`, `proptest`, and `cargo-mutants` in milliseconds on Linux, macOS, or CI — even when the outer app ships to a browser, edge worker, or native desktop.

---

## 3. Securing the Seams (Where Real Incidents Happen)

Individual functions rarely fail on their own; real bugs live in the **seams between layers**:

1. **Time-of-check to time-of-use (TOCTOU):**
   - *Desktop:* Revalidate live device identity three times (`Reval1 -> Authorize -> Reval2 -> Unmount -> Reval3 -> Write`) and refuse if the backing store or UUID shifts.
   - *Web/Cloud:* Resolve DNS once per hop, validate the entire answer set, connect strictly to the pinned IP, and confirm the connected peer IP before trusting a response. Never let an HTTP client follow redirects automatically.
2. **Replay and double-spend:**
   - Bind every sensitive action to a **single-use token with a short TTL** (`slot.take()` before performing any proof or I/O check), scoped to the exact target identity and operation.
3. **Cross-actor / stale-worker races:**
   - Assign a **monotonic `run_id`** in a coordinator state machine so a cancelled or superseded background worker can never overwrite or finalize a newer job.
   - On the web, enforce optimistic concurrency / revisioned state writes inside single-writer actors (e.g., one Durable Object or transactional row per tenant).
4. **Ambient authority & confused deputies:**
   - Never accept tenant IDs, roles, device paths, or internal headers from raw client payloads. Derive opaque handles and seats strictly from verified server/OS configuration.
5. **Privacy & oracle leaks:**
   - Use coarse, uniform errors on auth/token failures (no existence oracle).
   - Compare secrets with constant-time primitives.
   - Redact secrets and user-identifying labels through a pure boundary verified by **2-safety non-interference** (changing the secret input produces byte-for-byte identical redacted output).
6. **Fail-closed defaults:**
   - Missing config, failed parser, unavailable rate limiter, unknown filesystem layout, or clock skew must *deny* the action — never silently fall back to "allow."

---

## 4. The Verification Ladder in Plain Language

Each tool catches a **different** family of bugs. Using only one leaves blind spots:

| Rung | Tool | Plain-Language Question It Answers | Where to Run |
| :--- | :--- | :--- | :--- |
| **1. Static Hygiene** | `rustfmt`, `clippy -D warnings`, `#![forbid(unsafe_code)]`, `unwrap`/`expect`/`panic` denies | "Did we leave sloppy panics, raw pointers, or style drift anywhere?" | Every save / PR (local & CI) |
| **2. Conformance & Unit Tests** | `cargo test`, cross-tenant/matrix tests, `proptest` | "Do our known examples, matrices, and thousands of random inputs obey every rule?" | Every PR (local & CI) |
| **3. Concurrency Exhaustion** | `Loom` | "If threads interleave in the worst possible order, can a token be spent twice or a stale worker overwrite a new run?" | Every PR on pure core (fast on stable) |
| **4. Undefined Behavior X-Ray** | `Miri` (nightly) | "Did any low-level buffer or trait code trigger subtle memory UB or aliasing violations?" | CI / core changes |
| **5. Mathematical Proofs** | `Kani` (safety + 2-safety) | "For **every** possible input up to our bound, is it mathematically impossible to panic, overflow, bypass a guard, or leak a secret?" | CI on public repos / core changes |
| **6. Async Protocol Modeling** | `TLA+` (`TLC`) | "Across UI, backend, clock ticks, disconnects, and replay attacks, can the multi-step protocol ever reach a forbidden state?" | CI when protocol/FSM changes |
| **7. Test-Suite Self-Audit** | `cargo-mutants` | "If we deliberately inject a bug into our safety logic, do our tests actually notice and fail?" | Weekly / manual public CI + local |
| **8. Hostile-Byte Stressing** | `cargo-fuzz` | "Can random malformed files, URLs, headers, or OS outputs crash or stall our parsers?" | Weekly / manual public CI + local |
| **9. Supply Chain & Secrets** | `cargo-deny`, `cargo-audit`, `npm audit`, `gitleaks`, SBOM, reproducible artifact hashes | "Did we accidentally pull a vulnerable/unmaintained dependency, leak a secret, or lose build integrity?" | Every PR & release |

---

## 5. Day-1 Checklist for Any New High-Assurance App

- [ ] Split into `core` (pure Rust, zero framework deps) and `adapter` (OS/HTTP/DB/runtime).
- [ ] Enforce `#![forbid(unsafe_code)]`, `unwrap_used`/`expect_used`/`panic` denies, and `clippy -D warnings` from commit 1.
- [ ] Define a machine-checked dependency policy (`deny.toml`) and secret scanner (`gitleaks` / static PII gate) before pushing public.
- [ ] Model every irreversible action with a single-use TTL approval token + pre/post identity check.
- [ ] Enforce an explicit **fail-closed** contract across every network, filesystem, and authorization seam.
- [ ] Add `proptest` + `Loom` on every state machine, `Kani` proofs on every guard and redaction function (including 2-safety non-interference), and a small `TLA+` spec for multi-actor async choreography.
- [ ] Run `cargo-mutants` and `cargo-fuzz` on a weekly public CI schedule (free on public open-source repos) or locally before releases.
- [ ] Ship reproducible SHA-256 checksums and a toolchain manifest alongside every release artifact across every target OS.
