#!/usr/bin/env bash
# Reproducible M4/A2 standard/stress UI responsiveness and virtualization
# benchmark procedure.
#
# The release `responsiveness` test runs the docs/04 §1-style structural
# standard and stress fixtures in optimized builds and executes a 10-run
# per-fixture measurement protocol (plus edit-next-frame responsiveness and
# fixture validity checks). This script captures the host environment needed to
# interpret the numbers.
#
# Important scope:
# - This is host/developer evidence unless executed on an owner-approved
#   reference desktop matrix (docs/04 §1, docs/15 Q-04). The script does not
#   claim the current host is an approved reference system.
# - The 10 runs use warm OS page cache. A true cold-I/O measurement still
#   requires a controlled reference procedure (for example a fresh boot or an
#   explicit OS cache drop on the approved reference rig).
# - Timing thresholds are asserted only in optimized builds. Use the release
#   test command below.
#
# Usage:
#   bash crates/chipcomposer-gui/scripts/m4_responsiveness_benchmark.sh
# Optional:
#   CHIPCOMPOSER_M4_BENCH_OUT_DIR=/tmp/chipcomposer-a2-benchmark
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"
cd "$REPO_ROOT"

OUT_DIR="${CHIPCOMPOSER_M4_BENCH_OUT_DIR:-/tmp/chipcomposer-a2-benchmark}"
mkdir -p "$OUT_DIR"
LOG="$OUT_DIR/responsiveness.log"

{
    echo "== M4/A2 responsiveness benchmark environment =="
    echo "timestamp_utc: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "uname: $(uname -a)"
    if command -v lscpu >/dev/null 2>&1; then
        echo "cpu_model: $(lscpu | awk -F: '/^Model name:/ {gsub(/^[ \t]+/, "", $2); print $2; exit}')"
        echo "cpu_count: $(lscpu | awk -F: '/^CPU\(s\):/ {gsub(/^[ \t]+/, "", $2); print $2; exit}')"
    else
        echo "cpu_info: $(grep -m1 'model name' /proc/cpuinfo 2>/dev/null || echo unavailable)"
    fi
    echo "memory_total: $(free -h 2>/dev/null | awk '/^Mem:/ {print $2}' || echo unavailable)"
    echo "rustc: $(rustc --version 2>&1 || true)"
    echo "cargo: $(cargo --version 2>&1 || true)"
    echo "pinned_toolchain:"
    sed 's/^/  /' rust-toolchain.toml 2>/dev/null || echo "  unavailable"
    echo "git_head: $(git rev-parse HEAD 2>/dev/null || echo unavailable)"
    echo "git_worktree_status:"
    git status --short 2>/dev/null | sed 's/^/  /' || true
    echo "build_profile: release (optimized; timing thresholds active)"
    echo "command: cargo test -p chipcomposer-gui --release --locked --test responsiveness -- --nocapture --test-threads=1"
    echo
} | tee "$LOG"

set +e
cargo test -p chipcomposer-gui --release --locked --test responsiveness -- \
    --nocapture --test-threads=1 2>&1 | tee -a "$LOG"
status=${PIPESTATUS[0]}
set -e

echo
echo "benchmark_log: $LOG"
exit "$status"
