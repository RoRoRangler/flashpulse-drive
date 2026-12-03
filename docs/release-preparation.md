# Public release preparation

## Specification

Use `flashpulse` for internal identifiers and FlashPulse Drive for the product. Project links target `RoRoRangler/flashpulse-drive`. Offer the software under MIT or Apache-2.0 and direct vulnerability reports to GitHub Private Vulnerability Reporting.

## Architecture

The desktop binary calls `flashpulse_lib::run()`. The UI's `--flashpulse-*` aliases reference the existing `--fp-*` theme tokens. The SQLite startup migration retains the original database filename so existing installations can migrate the database and its sidecars.

## Build verification

Run `./scripts/verify-all.sh` from the repository root to check formatting, strict Clippy, Rust tests, frontend diagnostics, Vitest, the production build and static security checks.

## Before publication

- Verify that the destination repository's private reporting form accepts reports.
- Confirm that the conduct reporting mailbox in the contributor documents is monitored.
