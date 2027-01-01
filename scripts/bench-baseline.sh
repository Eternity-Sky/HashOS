#!/bin/bash
# HashOS Rust workspace baseline measurements.
#
# Measures (real, on the current machine):
#   - clean release build time
#   - release binary size of the hash-core baseline probe
#   - probe process startup time (wall clock, 20 runs -> median/mean)
#   - peak RSS of the probe (/usr/bin/time -v, Linux only)
#   - workspace crate count, third-party dependency count
#   - binary artifact list archived to OUT_DIR
#
# Output: markdown report to stdout and OUT_DIR/baseline.md
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="${1:-$REPO_ROOT/build-logs}"
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
REPORT="$OUT_DIR/baseline.md"
cd "$REPO_ROOT/rust"

command -v cargo >/dev/null || { echo "cargo not found" >&2; exit 1; }

# 1. Clean release build time ------------------------------------------------
cargo clean >/dev/null 2>&1 || true
BUILD_START=$(date +%s.%N)
cargo build --release --workspace --examples --locked > "$OUT_DIR/rust-release-build.log" 2>&1
BUILD_END=$(date +%s.%N)
BUILD_SECONDS=$(awk -v s="$BUILD_START" -v e="$BUILD_END" 'BEGIN { printf "%.2f", e - s }')

# 2. Binary size -------------------------------------------------------------
PROBE="$REPO_ROOT/rust/target/release/examples/baseline"
[ -f "$PROBE" ] || { echo "probe binary missing: $PROBE" >&2; exit 1; }
PROBE_BYTES=$(stat -c '%s' "$PROBE" 2>/dev/null || stat -f '%z' "$PROBE")
PROBE_KIB=$((PROBE_BYTES / 1024))

# 3. Startup time (20 runs, milliseconds) ------------------------------------
RUNS=20
TIMES_FILE="$OUT_DIR/startup-ms.txt"
: > "$TIMES_FILE"
for _ in $(seq 1 "$RUNS"); do
    S=$(date +%s%N)
    "$PROBE" > /dev/null
    E=$(date +%s%N)
    echo $(( (E - S) / 1000000 )) >> "$TIMES_FILE"
done
STARTUP_STATS=$(sort -n "$TIMES_FILE" | awk '{a[NR]=$1; sum+=$1} END { printf "min=%d ms, median=%d ms, mean=%.1f ms, max=%d ms (n=%d)", a[1], a[int((NR+1)/2)], sum/NR, a[NR], NR }')
STARTUP_MS_MEDIAN=$(sort -n "$TIMES_FILE" | awk '{a[NR]=$1} END { print a[int((NR+1)/2)] }')

# 4. Peak RSS (Linux) --------------------------------------------------------
if [ -x /usr/bin/time ] && /usr/bin/time -v true >/dev/null 2>&1; then
    /usr/bin/time -v "$PROBE" > /dev/null 2> "$OUT_DIR/probe-time.txt" || true
    PEAK_RSS_KB=$(grep -m1 "Maximum resident set size" "$OUT_DIR/probe-time.txt" | grep -oE '[0-9]+$' || echo "unknown")
else
    PEAK_RSS_KB="unavailable (no GNU time)"
fi

# 5. Dependency counts -------------------------------------------------------
META="$OUT_DIR/cargo-metadata.json"
cargo metadata --format-version 1 --locked > "$META"
read -r MEMBERS THIRD_PARTY <<< "$(python3 - "$META" <<'PY'
import json, sys
m = json.load(open(sys.argv[1]))
w = set(m["workspace_members"])
members = sum(1 for p in m["packages"] if p["id"] in w)
third = len(m["packages"]) - members
print(members, third)
PY
)"

# 6. Artifact archive --------------------------------------------------------
ARCHIVE="$OUT_DIR/rust-release-artifacts.tar.gz"
tar -czf "$ARCHIVE" -C "$REPO_ROOT/rust/target/release" examples/baseline

# 7. Report ------------------------------------------------------------------
TOOLCHAIN="$(rustc --version | tr '\n' ' ')"
{
    echo "# HashOS Rust baseline"
    echo
    echo "- Date (UTC): $(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "- Host: $(uname -srm)"
    echo "- Toolchain: $TOOLCHAIN"
    echo
    echo "| Metric | Value |"
    echo "|---|---|"
    echo "| Clean release build time | ${BUILD_SECONDS} s |"
    echo "| Probe binary size | ${PROBE_KIB} KiB (${PROBE_BYTES} bytes) |"
    echo "| Probe startup | ${STARTUP_STATS} |"
    echo "| Probe peak RSS | ${PEAK_RSS_KB} KiB |"
    echo "| Workspace crates | ${MEMBERS} |"
    echo "| Third-party crates | ${THIRD_PARTY} |"
    echo
    echo "Raw startup samples are in \`startup-ms.txt\`; artifacts in \`rust-release-artifacts.tar.gz\`."
} | tee "$REPORT"
