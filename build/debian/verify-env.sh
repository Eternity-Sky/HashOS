#!/bin/bash
# HashOS Debian 13 (Trixie) base environment verification.
#
# Runs inside a Debian 13 environment (container, chroot or VM). It:
#   1. checks OS release is Debian 13 (trixie)
#   2. refreshes APT and installs the base dependency set
#   3. verifies toolchain + systemd/D-Bus/Wayland base packages
#   4. compiles and tests hash-theme/hash-core with the Debian Rust toolchain
#   5. writes traceable logs and a package manifest to LOG_DIR
#
# Usage: build/debian/verify-env.sh [LOG_DIR]
# Environment:
#   HASH_SKIP_APT=1   skip apt-get install (offline re-run of build checks)
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
LOG_DIR="${1:-$REPO_ROOT/build-logs}"
mkdir -p "$LOG_DIR"
LOG_DIR="$(cd "$LOG_DIR" && pwd)"

OS_LOG="$LOG_DIR/debian-env.log"
exec > >(tee -a "$OS_LOG") 2>&1

log() { printf '[verify-env] %s\n' "$*"; }
fail() { printf '[verify-env] FAIL: %s\n' "$*" >&2; exit 1; }

log "start $(date -u +%Y-%m-%dT%H:%M:%SZ)"
log "repo: $REPO_ROOT"
log "log dir: $LOG_DIR"

# 1. OS check ---------------------------------------------------------------
[ -f /etc/os-release ] || fail "/etc/os-release not found"
# shellcheck disable=SC1091
. /etc/os-release
log "os: ${PRETTY_NAME:-unknown}"
if [ "${ID:-}" != "debian" ] || [ "${VERSION_CODENAME:-}" != "trixie" ]; then
    fail "expected Debian 13 trixie, got ID=${ID:-?} VERSION_CODENAME=${VERSION_CODENAME:-?}"
fi
cp /etc/os-release "$LOG_DIR/os-release.txt"

# 2. APT base dependencies --------------------------------------------------
BASE_PACKAGES=(
    build-essential git ca-certificates curl
    pkg-config cmake
    cargo rustc
    systemd dbus dbus-daemon
    libwayland-dev wayland-protocols
    libxkbcommon-dev libinput-dev libdrm-dev libudev-dev
    libegl1-mesa-dev libgles2-mesa-dev libgbm-dev
    libpipewire-0.3-dev
    network-manager
    xwayland
    fontconfig fonts-noto-cjk
    mesa-utils
)

if [ "${HASH_SKIP_APT:-0}" != "1" ]; then
    log "apt-get update"
    export DEBIAN_FRONTEND=noninteractive
    apt-get update | tee "$LOG_DIR/apt-update.log"
    log "installing ${#BASE_PACKAGES[@]} base packages"
    apt-get install -y --no-install-recommends "${BASE_PACKAGES[@]}" 2>&1 | tee "$LOG_DIR/apt-install.log"
else
    log "HASH_SKIP_APT=1: skipping apt-get"
fi

# 3. Toolchain and system dependency evidence -------------------------------
{
    echo "== rustc =="; rustc --version
    echo "== cargo =="; cargo --version
    echo "== systemd =="; systemctl --version | head -1 || true
    echo "== dbus =="; dbus-daemon --version | head -1 || true
    echo "== wayland =="; pkg-config --modversion wayland-server wayland-client 2>&1 || true
    echo "== xkbcommon =="; pkg-config --modversion xkbcommon 2>&1 || true
    echo "== libdrm =="; pkg-config --modversion libdrm 2>&1 || true
    echo "== gbm =="; pkg-config --modversion gbm 2>&1 || true
    echo "== libinput =="; pkg-config --modversion libinput 2>&1 || true
} | tee "$LOG_DIR/system-deps.log"

# Package manifest for traceability
if command -v dpkg-query >/dev/null 2>&1; then
    dpkg-query -W -f='${Package}\t${Version}\t${Architecture}\n' \
        > "$LOG_DIR/packages.tsv" 2>/dev/null || true
    log "package manifest entries: $(wc -l < "$LOG_DIR/packages.tsv")"
fi

# 4. Build and test workspace with the Debian podman Rust toolchain ----------
log "cargo build/test in $REPO_ROOT/rust"
(
    cd "$REPO_ROOT/rust"
    # Debian's cargo ignores rust-toolchain.toml; do not let rustup switch.
    unset RUSTUP_TOOLCHAIN || true
    cargo --version
    cargo build --workspace --examples --locked 2>&1 | tee "$LOG_DIR/cargo-build.log"
    cargo test --workspace --locked 2>&1 | tee "$LOG_DIR/cargo-test.log"
)

log "hash-theme compiled and tested on Debian 13"
log "done $(date -u +%Y-%m-%dT%H:%M:%SZ)"
