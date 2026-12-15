#!/usr/bin/env bash
# ==============================================================================
# FlashPulse Drive - One-Command Verifier (`scripts/verify-all.sh`)
# ==============================================================================
# Independently verifies claims in README.md, ARCHITECTURE.md, and SECURITY.md:
#   1. cargo fmt --all -- --check
#   2. cargo clippy --workspace --all-targets -- -D warnings
#   3. cargo test --workspace
#   4. RUSTFLAGS="--cfg loom" cargo test -p flashpulse-core --lib loom_tests
#   5. Optional Miri check: cargo +nightly miri test -p flashpulse-core
#   6. Optional Kani proofs: cargo kani -p flashpulse-core
#   7. Optional supply-chain audit: cargo deny check
#   8. npm run check (svelte-check)
#   9. npm test (vitest)
#  10. npm run build (vite build)
#  11. Optional npm audit (--omit=dev --audit-level=high)
#  12. Static security & PII hygiene check (Python 3)
# ==============================================================================

set -euo pipefail

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

STEPS_PASSED=0
STEPS_SKIPPED=0
TOTAL_STEPS=12

log_step() {
  echo -e "\n${BLUE}==> [Step $1/$TOTAL_STEPS] $2${NC}"
}

success() {
  echo -e "${GREEN}[PASS] $1${NC}"
  STEPS_PASSED=$((STEPS_PASSED + 1))
}

skipped() {
  echo -e "${YELLOW}[SKIPPED] $1${NC}"
  STEPS_SKIPPED=$((STEPS_SKIPPED + 1))
}

fail() {
  echo -e "${RED}[FAIL] $1${NC}"
  exit 1
}

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

echo -e "${BLUE}==============================================================================${NC}"
echo -e "${BLUE} FlashPulse Drive - Independent Verification Suite                            ${NC}"
echo -e "${BLUE}==============================================================================${NC}"

# 1. Rust Formatting Check
log_step 1 "Checking Rust formatting (cargo fmt --all -- --check)"
if cargo fmt --all -- --check; then
  success "Rust formatting check passed"
else
  fail "Rust formatting check failed. Run 'cargo fmt --all' to fix."
fi

# 2. Rust Clippy Check
log_step 2 "Running strict Clippy lint checks (cargo clippy --workspace --all-targets -- -D warnings)"
if cargo clippy --workspace --all-targets -- -D warnings; then
  success "Clippy checks passed with zero warnings"
else
  fail "Clippy checks failed. Fix all lint warnings before shipping."
fi

# 3. Rust Workspace Tests
log_step 3 "Running Rust workspace tests (unit tests, proptest, MockDiskRunner, WorkerCoordinator)"
if cargo test --workspace; then
  success "All Rust workspace tests passed"
else
  fail "Rust workspace tests failed."
fi

# 4. Loom Exhaustive Concurrency Model Checking
log_step 4 "Running Loom concurrency model checking (flashpulse-core loom_tests)"
if RUSTFLAGS="--cfg loom" cargo test -p flashpulse-core --lib loom_tests; then
  success "Loom concurrency model checking passed"
else
  fail "Loom concurrency model checking failed."
fi

# 5. Optional Nightly Miri Check
log_step 5 "Checking optional nightly Miri UB analyzer (flashpulse-core)"
if rustup toolchain list 2>/dev/null | grep -q nightly && cargo +nightly miri --version >/dev/null 2>&1; then
  echo "Nightly toolchain and Miri detected. Running Miri on flashpulse-core..."
  if PROPTEST_CASES="${PROPTEST_CASES:-16}" MIRIFLAGS="${MIRIFLAGS:--Zmiri-disable-isolation}" cargo +nightly miri test -p flashpulse-core; then
    success "Miri undefined behavior check passed"
  else
    fail "Miri undefined behavior check failed."
  fi
else
  skipped "Miri not run (nightly toolchain with miri component not installed)"
  echo "   To install & run locally:"
  echo "   rustup toolchain install nightly --component miri && cargo +nightly miri test -p flashpulse-core"
fi

# 6. Optional Kani Bounded Model Checking
log_step 6 "Checking optional Kani bounded model-checking proofs (flashpulse-core)"
if command -v cargo-kani >/dev/null 2>&1; then
  echo "cargo-kani detected. Running formal proofs on flashpulse-core..."
  if cargo kani -p flashpulse-core; then
    success "Kani formal verification proofs passed"
  else
    fail "Kani formal verification proofs failed."
  fi
else
  skipped "Kani not run (cargo-kani not installed)"
  echo "   To install & run locally:"
  echo "   cargo install --locked kani-verifier && cargo kani setup && cargo kani -p flashpulse-core"
fi

# 7. Optional cargo-deny Supply-Chain Check
log_step 7 "Checking optional Rust supply-chain advisories & licenses (cargo deny check)"
if command -v cargo-deny >/dev/null 2>&1; then
  if cargo deny check; then
    success "cargo-deny supply-chain policy check passed"
  else
    fail "cargo-deny check failed. Review advisories/licenses in deny.toml."
  fi
else
  skipped "cargo-deny not run (cargo-deny not installed)"
  echo "   To install & run locally:"
  echo "   cargo install --locked cargo-deny && cargo deny check"
fi

# 8. Svelte Type Checking
log_step 8 "Running Svelte type checking (npm run check)"
if npm run check; then
  success "Svelte type checking passed"
else
  fail "Svelte type checking failed."
fi

# 9. Frontend Unit Tests
log_step 9 "Running frontend unit tests (npm test)"
if npm test; then
  success "Frontend unit tests passed"
else
  fail "Frontend unit tests failed."
fi

# 10. Vite Production Build
log_step 10 "Running Vite production build (npm run build)"
if npm run build; then
  success "Vite production build completed"
else
  fail "Vite production build failed."
fi

# 11. Optional npm Production Audit
log_step 11 "Checking npm production dependencies (npm audit --omit=dev --audit-level=high)"
if AUDIT_OUT=$(npm audit --omit=dev --audit-level=high 2>&1); then
  echo "$AUDIT_OUT"
  success "npm production dependency audit passed"
elif echo "$AUDIT_OUT" | grep -qiE "ENOTFOUND|EAI_AGAIN|ETIMEDOUT|network"; then
  skipped "npm audit skipped (offline / npm registry unreachable)"
else
  echo "$AUDIT_OUT"
  fail "npm audit reported high or critical production vulnerabilities."
fi

# 12. Static Security & PII Hygiene Check (Python 3)
log_step 12 "Running static security & PII hygiene checks"
if ! command -v python3 >/dev/null 2>&1; then
  fail "python3 is required for static security & PII hygiene checks."
fi

if python3 -c '
import pathlib
import re
import sys

root = pathlib.Path(".")
skip_dirs = {".git", "node_modules", "target", ".svelte-kit", "dist"}

# Generic checks with synthetic-fixture allowlists so this script contains zero personal info.
user_home_re = re.compile(r"/Users/([A-Za-z0-9._-]+)/")
allowed_home_users = {"demo", "test", "x", "user", "example", "runner"}
personal_env_re = re.compile(r"\.claud" + r"e[/\\]\.env")
browser_mock = "Browser" + "Mock"
git_cmd_re = re.compile(r"Command::new\(\s*\"git\"\s*\)")
chmod_666_re = re.compile(r"\bchmod\s+0?666\b")
chmod_cmd_re = re.compile(r"Command::new\(\s*\"chmod\"\s*\)")

chmod_hits = []
xss_hits = []
git_cmd_hits = []
pii_hits = []
dist_mock_hits = []

def iter_files(base: pathlib.Path, exts=None, include_dist=False):
    if not base.exists():
        return
    for p in sorted(base.rglob("*")):
        if not p.is_file():
            continue
        if any((part in skip_dirs and not (include_dist and part == "dist")) for part in p.parts):
            continue
        if exts is not None and p.suffix not in exts:
            continue
        yield p

def read_text_safe(p: pathlib.Path):
    try:
        return p.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        return None

# 9a. Zero actual chmod 666 command invocations in Rust/Svelte/TS/scripts (excluding comments & audit prose)
for area in [root / "src-tauri" / "src", root / "crates", root / "src", root / "scripts"]:
    for p in iter_files(area, {".rs", ".svelte", ".ts", ".js", ".sh"}):
        if p.name == "verify-all.sh":
            continue
        text = read_text_safe(p)
        if text is None:
            continue
        lines = text.splitlines()
        for idx, line in enumerate(lines, 1):
            stripped = line.strip()
            if stripped.startswith(("//", "///", "//!", "#", "*")):
                continue
            code_part = line.split("//", 1)[0] if p.suffix in {".rs", ".ts", ".js"} else line
            lower = code_part.lower()
            is_audit_prose = any(tok in lower for tok in ("removed", "no chmod", "zero chmod", "weakening removed", "avoids", "never"))
            if chmod_666_re.search(code_part) and not is_audit_prose:
                chmod_hits.append(f"{p}:{idx}: {stripped}")
            if chmod_cmd_re.search(code_part):
                window = "\n".join(lines[max(0, idx - 1):min(len(lines), idx + 4)])
                if re.search(r"\"0?666\"", window):
                    chmod_hits.append(f"{p}:{idx}: {stripped}")

# 9b. Zero {@html XSS sinks in src/
for p in iter_files(root / "src", {".svelte", ".ts", ".js", ".html"}):
    text = read_text_safe(p)
    if text is None:
        continue
    for idx, line in enumerate(text.splitlines(), 1):
        if "{@html" in line:
            xss_hits.append(f"{p}:{idx}: {line.strip()}")

# 9c. Zero Command::new("git") in Rust
for area in [root / "src-tauri", root / "crates"]:
    for p in iter_files(area, {".rs"}):
        text = read_text_safe(p)
        if text is None:
            continue
        for idx, line in enumerate(text.splitlines(), 1):
            stripped = line.strip()
            if stripped.startswith(("//", "///", "//!")):
                continue
            if git_cmd_re.search(line.split("//", 1)[0]):
                git_cmd_hits.append(f"{p}:{idx}: {stripped}")

# 9d. Zero personal path or private setup leaks in source/docs/dist
for p in iter_files(root, include_dist=True):
    text = read_text_safe(p)
    if text is None:
        continue
    for idx, line in enumerate(text.splitlines(), 1):
        for m in user_home_re.finditer(line):
            if m.group(1) not in allowed_home_users:
                pii_hits.append(f"{p}:{idx}: {line.strip()}")
                break
        if personal_env_re.search(line):
            pii_hits.append(f"{p}:{idx}: {line.strip()}")

# 9e. Zero BrowserMock strings in dist/
dist_dir = root / "dist"
if not dist_dir.is_dir():
    print("  [FAIL] dist/ directory missing after build step.", file=sys.stderr)
    sys.exit(1)

for p in iter_files(dist_dir, include_dist=True):
    text = read_text_safe(p)
    if text is None:
        continue
    for idx, line in enumerate(text.splitlines(), 1):
        if browser_mock in line:
            dist_mock_hits.append(f"{p}:{idx}")

checks = [
    ("Zero actual chmod 666 command invocations", chmod_hits),
    ("Zero {@html XSS sinks in src/", xss_hits),
    ("Zero Command::new(\"git\") in Rust", git_cmd_hits),
    ("Zero personal home path leaks in source/docs/dist", pii_hits),
    (f"Zero {browser_mock} strings in dist/", dist_mock_hits),
]

failed = False
for label, hits in checks:
    if hits:
        print(f"  [FAIL] {label} ({len(hits)} hit(s)):")
        for h in hits[:10]:
            print(f"         {h}")
        failed = True
    else:
        print(f"  [PASS] {label}")

sys.exit(1 if failed else 0)
'; then
  success "Static security & PII hygiene checks passed"
else
  fail "Static security & PII hygiene checks failed."
fi

echo -e "\n${BLUE}==============================================================================${NC}"
echo -e "${GREEN} Verification complete: $STEPS_PASSED passed, $STEPS_SKIPPED optional skipped (0 failed).${NC}"
echo -e "${BLUE}==============================================================================${NC}"
