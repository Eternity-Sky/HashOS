#!/bin/bash
# HashOS UI prototype measurements (iced / Slint / egui).
#
# Collects real, measured data on the current host:
#   - per-crate clean release build time in an isolated target dir
#     (each crate pays its own full dependency compile, so build times
#     are comparable)
#   - release binary size (archived to OUT_DIR/bin-<name>)
#   - dependency count for the host target (cargo tree --target, unique lines)
#   - --probe startup time (20 runs, median milliseconds)
#   - optional GUI smoke test under xvfb with timeout (pass/timeout/crash)
#
# Not measured here (reported as "not measured"): true interactive GUI
# startup latency, live idle RAM/CPU in a running GUI session, DPI scaling
# behavior, Wayland session rendering, low-end GPU behavior.
#
# Usage: prototypes/bench.sh [OUT_DIR]
set -uo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="${1:-$REPO_ROOT/build-logs/prototypes}"
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
mkdir -p "$OUT_DIR/bin"
cd "$REPO_ROOT/prototypes"

HOST_TARGET="$(rustc -vV | awk '/^host:/ { print $2 }')"

RESULTS="$OUT_DIR/prototypes.csv"
echo "framework,build_seconds,binary_bytes,deps_entries,probe_median_ms,gui_smoke" > "$RESULTS"

for crate in proto-iced proto-slint proto-egui; do
    name="${crate#proto-}"
    TGT="$OUT_DIR/target-$name"
    rm -rf "$TGT"

    S=$(date +%s.%N)
    if ! CARGO_TARGET_DIR="$TGT" cargo build --release --locked -p "$crate" > "$OUT_DIR/build-$name.log" 2>&1; then
        E=$(date +%s.%N)
        SECS=$(awk -v s="$S" -v e="$E" 'BEGIN { printf "%.2f", e - s }')
        echo "$name,$SECS,,,not_run,build_failed" >> "$RESULTS"
        rm -rf "$TGT"
        continue
    fi
    E=$(date +%s.%N)
    SECS=$(awk -v s="$S" -v e="$E" 'BEGIN { printf "%.2f", e - s }')

    BIN="$TGT/release/$crate"
    BYTES=$(stat -c '%s' "$BIN" 2>/dev/null || stat -f '%z' "$BIN" 2>/dev/null || echo 0)
    cp "$BIN" "$OUT_DIR/bin/$name" 2>/dev/null || true

    cargo tree --locked -p "$crate" -e normal --target "$HOST_TARGET" --prefix none 2>/dev/null | sort -u > "$OUT_DIR/deps-$name.txt"
    DEPS=$(wc -l < "$OUT_DIR/deps-$name.txt" | tr -d ' ')

    : > "$OUT_DIR/startup-$name-ms.txt"
    for _ in $(seq 1 20); do
        S=$(date +%s%N); "$BIN" --probe > /dev/null 2>&1; E=$(date +%s%N)
        echo $(( (E - S) / 1000000 )) >> "$OUT_DIR/startup-$name-ms.txt"
    done
    MEDIAN=$(sort -n "$OUT_DIR/startup-$name-ms.txt" | awk '{a[NR]=$1} END { print a[int((NR+1)/2)] }')

    SMOKE="not_run"
    if command -v xvfb-run >/dev/null 2>&1; then
        if timeout 15 xvfb-run -a "$BIN" > "$OUT_DIR/gui-$name.log" 2>&1; then
            SMOKE="exited_0"
        else
            code=$?
            if [ "$code" -eq 124 ]; then
                SMOKE="window_alive_at_15s_timeout"
            else
                SMOKE="failed_exit_$code"
            fi
        fi
    fi
    echo "$name,$SECS,$BYTES,$DEPS,$MEDIAN,$SMOKE" >> "$RESULTS"
    rm -rf "$TGT"
done

{
    echo "# HashOS UI prototype measurements"
    echo
    echo "- Date (UTC): $(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "- Host: $(uname -srm)"
    echo "- Toolchain: $(rustc --version)"
    echo "- Host target: $HOST_TARGET"
    echo
    echo "| Framework | Clean build (s) | Binary (bytes) | Dep entries | Probe median (ms) | GUI smoke |"
    echo "|---|---|---|---|---|---|"
    tail -n +2 "$RESULTS" | awk -F, '{printf "| %s | %s | %s | %s | %s | %s |\n", $1, $2, $3, $4, $5, $6}'
    echo
    echo "Notes:"
    echo "- \`--probe\` only maps HashTheme tokens without opening a window; it is a process/theme baseline, not GUI startup."
    echo "- Each crate builds in a fresh isolated target dir, so \`clean build\` includes that crate's full dependency compile."
    echo "- Dep entries = unique lines from \`cargo tree -p <crate> -e normal --target $HOST_TARGET --prefix none\` (includes the workspace crate itself)."
    echo "- GUI smoke runs under xvfb (X11) with a 15 s timeout; exit 124 means the window stayed alive for 15 s."
    echo "- Not measured here: interactive GUI startup latency, idle RAM/CPU in a live GUI session, Wayland session rendering, DPI scaling, low-end GPU and software rendering, CJK font glyph coverage."
} | tee "$OUT_DIR/prototypes.md"
