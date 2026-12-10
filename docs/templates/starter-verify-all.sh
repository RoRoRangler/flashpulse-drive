#!/usr/bin/env bash
# Starter one-command local verifier & static guardrail gate.
# Copy to `scripts/verify-all.sh` and customize crate/directory names.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

echo "==> [1/5] Rust Formatting"
cargo fmt --all -- --check

echo "==> [2/5] Strict Clippy (-D warnings)"
cargo clippy --workspace --all-targets -- -D warnings

echo "==> [3/5] Rust Workspace Tests"
cargo test --workspace

echo "==> [4/5] Optional Local Formal Tools (Miri & Kani)"
if rustup toolchain list 2>/dev/null | grep -q nightly && cargo +nightly miri --version >/dev/null 2>&1; then
  PROPTEST_CASES="${PROPTEST_CASES:-16}" MIRIFLAGS="${MIRIFLAGS:--Zmiri-disable-isolation}" cargo +nightly miri test -p my-core
else
  echo "[SKIPPED] Nightly Miri not installed"
fi

if command -v cargo-kani >/dev/null 2>&1; then
  cargo kani -p my-core --output-format=terse
else
  echo "[SKIPPED] cargo-kani not installed"
fi

echo "==> [5/5] Static Security & Hygiene Gate"
python3 - <<'PY'
import pathlib, re, sys

root = pathlib.Path(".")
skip_dirs = {".git", "node_modules", "target", "dist"}
banned_code_patterns = [
    ("chmod 666 invocation", re.compile(r"\bchmod\s+0?666\b")),
    ("Raw HTML injection sink", re.compile(r"\{@html\b")),
]
user_home_re = re.compile(r"/Users/([A-Za-z0-9._-]+)/")
allowed_home_users = {"demo", "test", "x", "user", "example", "runner"}

failures = []
for path in sorted(root.rglob("*")):
    if not path.is_file() or any(p in skip_dirs for p in path.parts):
        continue
    if path.name == "verify-all.sh" or path.suffix in {".png", ".jpg", ".lock"}:
        continue
    try:
        text = path.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        continue
    for lineno, line in enumerate(text.splitlines(), 1):
        for label, pat in banned_code_patterns:
            if pat.search(line):
                failures.append(f"{path}:{lineno}: {label}")
        for m in user_home_re.finditer(line):
            if m.group(1) not in allowed_home_users:
                failures.append(f"{path}:{lineno}: personal home path /Users/{m.group(1)}/")

if failures:
    print("\n".join(failures), file=sys.stderr)
    sys.exit(1)
print("[PASS] Static security & hygiene checks passed")
PY
