#!/bin/bash
# HashOS T1.4 QEMU boot test for the built live ISO.
#
# Usage: build/iso/qemu-test.sh <ISO> <OUT_DIR> [bios|uefi]
# Boots the ISO with QEMU (TCG), waits for the in-guest HashOS verification
# markers on the serial console, captures a screenshot and writes reports.
#
# Exit codes: 0 verification OK; 1 verification failed/timeout/missing marker.
set -uo pipefail

ISO="${1:?usage: qemu-test.sh <ISO> <OUT_DIR> [bios|uefi]}"
OUT_DIR="${2:?usage: qemu-test.sh <ISO> <OUT_DIR> [bios|uefi]}"
MODE="${3:-bios}"
BOOT_TIMEOUT="${QEMU_BOOT_TIMEOUT:-480}"

ISO="$(cd "$(dirname "$ISO")" && pwd)/$(basename "$ISO")"
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
SERIAL="$OUT_DIR/serial-$MODE.log"
MONITOR="$OUT_DIR/monitor-$MODE.sock"
QEMU_OUT="$OUT_DIR/qemu-$MODE.out"
SHOT_PPM="$OUT_DIR/screen-$MODE.ppm"
SHOT_PNG="$OUT_DIR/screen-$MODE.png"
METRICS="$OUT_DIR/metrics-$MODE.txt"

log() { printf '[qemu-test] %s\n' "$*"; }

[ -f "$ISO" ] || { log "ISO not found: $ISO"; exit 1; }
command -v qemu-system-x86_64 >/dev/null || { log "qemu-system-x86_64 not installed"; exit 1; }

QEMU_ARGS=(
    -machine q35
    -m 2048
    -smp 2
    -accel tcg
    -cpu max
    -cdrom "$ISO"
    -boot d
    -netdev user,id=n0
    -device e1000,netdev=n0
    -vga std
    -display none
    -serial "file:$SERIAL"
    -monitor "unix:$MONITOR,server,nowait"
    -no-reboot
)

if [ "$MODE" = "uefi" ]; then
    OVMF_CODE=""
    for c in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd /usr/share/ovmf/OVMF.fd; do
        if [ -f "$c" ]; then OVMF_CODE="$c"; break; fi
    done
    OVMF_VARS=""
    for v in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF/OVMF_VARS.fd; do
        if [ -f "$v" ]; then OVMF_VARS="$v"; break; fi
    done
    if [ -z "$OVMF_CODE" ]; then
        log "OVMF firmware not found; cannot run UEFI mode"
        echo "result=skipped_missing_ovmf" > "$METRICS"
        exit 1
    fi
    if [ -n "$OVMF_VARS" ]; then
        cp "$OVMF_VARS" "$OUT_DIR/ovmf-vars-$MODE.fd"
        QEMU_ARGS+=(
            -drive "if=pflash,format=raw,readonly=on,file=$OVMF_CODE"
            -drive "if=pflash,format=raw,file=$OUT_DIR/ovmf-vars-$MODE.fd"
        )
    else
        QEMU_ARGS+=(-bios "$OVMF_CODE")
    fi
fi

rm -f "$SERIAL" "$MONITOR" "$QEMU_OUT" "$SHOT_PPM" "$SHOT_PNG"
log "mode=$MODE iso=$ISO timeout=${BOOT_TIMEOUT}s"
START=$(date +%s)
qemu-system-x86_64 "${QEMU_ARGS[@]}" > "$QEMU_OUT" 2>&1 &
QPID=$!

# The live-build boot menu (syslinux BIOS / GRUB UEFI) waits for Enter by
# default. Press Enter through the QEMU monitor until the kernel starts.
(
    sleep 12
    for _ in $(seq 1 18); do
        if [ -S "$MONITOR" ] && command -v socat >/dev/null 2>&1; then
            printf 'sendkey ret\n' | timeout 5 socat - "UNIX-CONNECT:$MONITOR" >/dev/null 2>&1 || true
        fi
        sleep 4
    done
) &
PRESS_PID=$!

screenshot() {
    if [ -S "$MONITOR" ]; then
        if command -v socat >/dev/null 2>&1; then
            printf 'screendump %s\n' "$SHOT_PPM" | timeout 10 socat - "UNIX-CONNECT:$MONITOR" >/dev/null 2>&1 || true
        fi
        if [ -s "$SHOT_PPM" ] && command -v convert >/dev/null 2>&1; then
            convert "$SHOT_PPM" "$SHOT_PNG" >/dev/null 2>&1 || true
        fi
    fi
}

RESULT="timeout"
MARKER_LINE=""
END=$START
while true; do
    NOW=$(date +%s)
    if grep -q 'HASHOS_VERIFY_OK' "$SERIAL" 2>/dev/null; then
        RESULT="ok"
        MARKER_LINE=$(grep -m1 'HASHOS_VERIFY_RESULT=' "$SERIAL" 2>/dev/null || true)
        END=$NOW
        break
    fi
    if grep -q 'HASHOS_VERIFY_FAIL' "$SERIAL" 2>/dev/null; then
        RESULT="verify_fail"
        MARKER_LINE=$(grep -m1 'HASHOS_VERIFY_RESULT=' "$SERIAL" 2>/dev/null || true)
        END=$NOW
        break
    fi
    if grep -qiE 'Kernel panic|end Kernel panic|not syncing' "$SERIAL" 2>/dev/null; then
        RESULT="kernel_panic"
        END=$NOW
        break
    fi
    if ! kill -0 "$QPID" 2>/dev/null; then
        RESULT="qemu_exited"
        END=$NOW
        break
    fi
    if [ $((NOW - START)) -ge "$BOOT_TIMEOUT" ]; then
        RESULT="timeout"
        END=$NOW
        break
    fi
    sleep 3
done

sleep 3
kill "$PRESS_PID" 2>/dev/null || true
screenshot

# Clean shutdown test: ask the guest to power off via ACPI and verify QEMU exits.
SHUTDOWN_RESULT="skipped"
if [ "$RESULT" = "ok" ]; then
    SHUTDOWN_RESULT="timeout"
    if [ -S "$MONITOR" ] && command -v socat >/dev/null 2>&1; then
        printf 'system_powerdown\n' | timeout 10 socat - "UNIX-CONNECT:$MONITOR" >/dev/null 2>&1 || true
        for _ in $(seq 1 60); do
            if ! kill -0 "$QPID" 2>/dev/null; then
                SHUTDOWN_RESULT="ok"
                break
            fi
            sleep 1
        done
    fi
    if [ "$SHUTDOWN_RESULT" = "ok" ]; then
        wait "$QPID" 2>/dev/null || true
    else
        RESULT="shutdown_failed"
    fi
fi
QEMU_RSS_KB=$(ps -o rss= -p "$QPID" 2>/dev/null | tr -d ' ' || true)
QEMU_PEAK_KB=""
if [ -r "/proc/$QPID/status" ]; then
    QEMU_PEAK_KB=$(awk '/VmHWM:/ {print $2}' "/proc/$QPID/status" 2>/dev/null || true)
fi

kill "$QPID" 2>/dev/null || true
sleep 1
kill -9 "$QPID" 2>/dev/null || true
wait "$QPID" 2>/dev/null || true

BOOT_WALL_SECONDS=$((END - START))
UPTIME_LINE=$(grep -m1 'HASHOS_UPTIME_SECONDS=' "$SERIAL" 2>/dev/null || true)
CHECKS_LINE=$(grep -m1 'HASHOS_VERIFY_RESULT=' "$SERIAL" 2>/dev/null || true)
WM_BACKEND=$(grep -m1 '^HASHOS_WM_BACKEND=' "$SERIAL" 2>/dev/null | cut -d= -f2- || true)
DRM_VALIDATED=$(grep -m1 '^HASHOS_DRM_BACKEND_VALIDATED=' "$SERIAL" 2>/dev/null | cut -d= -f2- || true)
DIAG_CATEGORY=$(grep -m1 '^HASHOS_DIAG_CATEGORY=' "$SERIAL" 2>/dev/null | cut -d= -f2- || true)
DESKTOP_READY=no
if grep -q '^HASHOS_PANEL_READY' "$SERIAL" 2>/dev/null; then
    DESKTOP_READY=yes
fi

{
    echo "mode=$MODE"
    echo "result=$RESULT"
    echo "clean_shutdown=$SHUTDOWN_RESULT"
    echo "desktop_ready=$DESKTOP_READY"
    echo "wm_backend=${WM_BACKEND:-unknown}"
    echo "drm_backend_validated=${DRM_VALIDATED:-unknown}"
    echo "diag_category=${DIAG_CATEGORY:-none}"
    echo "boot_wall_seconds=$BOOT_WALL_SECONDS"
    echo "qemu_rss_kb=${QEMU_RSS_KB:-unknown}"
    echo "qemu_peak_rss_kb=${QEMU_PEAK_KB:-unknown}"
    echo "marker=${MARKER_LINE:-none}"
    echo "uptime_line=${UPTIME_LINE:-none}"
    echo "checks=${CHECKS_LINE:-none}"
    echo "serial_log=$SERIAL"
    echo "screenshot=$SHOT_PNG"
    echo "screenshot_exists=$( [ -s "$SHOT_PNG" ] && echo yes || echo no )"
} > "$METRICS"

if [ "${WM_BACKEND:-}" = "drm" ]; then
    BACKEND_NOTE="DRM/KMS hardware backend (validated)"
elif [ "${WM_BACKEND:-}" = "headless" ]; then
    BACKEND_NOTE="Headless fallback (virtual GPU has no usable DRM/KMS; DRM hardware backend NOT validated)"
else
    BACKEND_NOTE="Unknown / not reached"
fi

REPORT="$OUT_DIR/qemu-report-$MODE.md"
{
    echo "## QEMU boot test ($MODE)"
    echo
    echo "| Metric | Value |"
    echo "|---|---|"
    echo "| Result | $RESULT |"
    echo "| Desktop ready (HashWM + socket + shell + panel/background layers) | $DESKTOP_READY |"
    echo "| HashWM backend | ${WM_BACKEND:-unknown} — $BACKEND_NOTE |"
    echo "| DRM/KMS backend validated | ${DRM_VALIDATED:-unknown} |"
    echo "| Failure category | ${DIAG_CATEGORY:-none} |"
    echo "| Clean shutdown (ACPI powerdown) | $SHUTDOWN_RESULT |"
    echo "| Boot wall time to marker | ${BOOT_WALL_SECONDS} s |"
    echo "| QEMU peak RSS | ${QEMU_PEAK_KB:-unknown} KiB |"
    echo "| Screenshot | $( [ -s "$SHOT_PNG" ] && echo "$SHOT_PNG" || echo "not captured" ) |"
    echo "| Serial log | $SERIAL |"
    echo
    echo "Serial markers (full):"
    echo '```'
    grep -E '^HASHOS_|^CHECK ' "$SERIAL" 2>/dev/null | grep -v 'HASHOS_WM_STATUS\|HASHOS_SHELL_STATUS' || echo "(no markers in serial log)"
    echo '```'
} > "$REPORT"

log "result=$RESULT desktop_ready=$DESKTOP_READY backend=${WM_BACKEND:-unknown} boot=${BOOT_WALL_SECONDS}s rss=${QEMU_RSS_KB:-unknown}KiB"
if [ "$RESULT" != "ok" ]; then
    log "serial log tail:"
    tail -n 120 "$SERIAL" 2>/dev/null || true
    log "qemu stderr tail:"
    tail -n 20 "$QEMU_OUT" 2>/dev/null || true
    exit 1
fi
exit 0
