#!/bin/bash
# HashOS Debian 13 (Trixie) base environment verification.
#
# Runs inside a Debian 13 environment (container, chroot or VM). It:
#   1. checks OS release is Debian 13 (trixie)
#   2. refreshes APT and installs the base dependency set
#   3. installs the pinned rustup toolchain (Debian 13's rustc 1.85 is too old)
#   4. verifies toolchain + systemd/D-Bus/Wayland base packages
#   5. writes traceable logs and a package manifest to LOG_DIR
#   6. builds and tests the Rust workspace with the pinned toolchain
#
# Usage: build/debian/verify-env.sh [LOG_DIR]
# Environment:
#   HASH_SKIP_APT=1        skip apt-get install (offline re-run of build checks)
#   HASH_RUST_TOOLCHAIN    override the pinned rustup toolchain (default 1.101.0)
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
RUST_TOOLCHAIN="${HASH_RUST_TOOLCHAIN:-1.101.0}"

# Debian 13's packaged cargo/rustc is 1.85.1. calloop 0.14 and
# wayland-protocols 0.32 require Rust 1.86+, so the distribution toolchain is
# intentionally not installed/used; the pinned rustup toolchain is installed
# below and used for every build and test step.
BASE_PACKAGES=(
    build-essential git ca-certificates curl
    pkg-config cmake
    systemd dbus dbus-daemon
    libwayland-dev wayland-protocols
    libxkbcommon-dev libinput-dev libdrm-dev libudev-dev
    libseat-dev libpixman-1-dev
    libegl1-mesa-dev libgles2-mesa-dev libgbm-dev
    libpipewire-0.3-dev
    network-manager
    xwayland
    fontconfig fonts-noto-cjk fonts-dejavu-core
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

# 3. Rust toolchain: pinned rustup toolchain --------------------------------
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export PATH="$CARGO_HOME/bin:$PATH"

log "installing pinned rustup toolchain $RUST_TOOLCHAIN (RUSTUP_HOME=$RUSTUP_HOME CARGO_HOME=$CARGO_HOME)"
if ! command -v rustup >/dev/null 2>&1; then
    if ! curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | \
        sh -s -- -y --profile minimal --default-toolchain "$RUST_TOOLCHAIN" \
            > "$LOG_DIR/rustup-install.log" 2>&1; then
        log "rustup install failed"
        cat "$LOG_DIR/rustup-install.log" || true
        exit 1
    fi
else
    rustup toolchain install "$RUST_TOOLCHAIN" --profile minimal \
        >> "$LOG_DIR/rustup-install.log" 2>&1 || {
        log "rustup toolchain install failed"
        cat "$LOG_DIR/rustup-install.log" || true
        exit 1
    }
fi
export RUSTUP_TOOLCHAIN="$RUST_TOOLCHAIN"
# Make the pinned toolchain the active one for every child process.
rustup default "$RUST_TOOLCHAIN" >> "$LOG_DIR/rustup-install.log" 2>&1 || true

RUSTC_BIN="$(command -v rustc || true)"
CARGO_BIN="$(command -v cargo || true)"
log "rustc path: ${RUSTC_BIN:-missing}"
log "cargo path: ${CARGO_BIN:-missing}"
[ -n "$RUSTC_BIN" ] || fail "rustc not found after rustup install"
[ -n "$CARGO_BIN" ] || fail "cargo not found after rustup install"
case "$RUSTC_BIN" in
    "$CARGO_HOME"/bin/*) ;;
    *) fail "rustc is not from the pinned rustup toolchain ($CARGO_HOME/bin): $RUSTC_BIN" ;;
esac
case "$CARGO_BIN" in
    "$CARGO_HOME"/bin/*) ;;
    *) fail "cargo is not from the pinned rustup toolchain ($CARGO_HOME/bin): $CARGO_BIN" ;;
esac
RUSTC_VERSION="$(rustc --version)"
CARGO_VERSION="$(cargo --version)"
log "rustc: $RUSTC_VERSION"
log "cargo: $CARGO_VERSION"
case "$RUSTC_VERSION" in
    "rustc $RUST_TOOLCHAIN "*) ;;
    *) fail "expected rustc $RUST_TOOLCHAIN, got $RUSTC_VERSION" ;;
esac
rustup show active-toolchain | tee "$LOG_DIR/rust-toolchain.txt"

# 4. Toolchain and system dependency evidence -------------------------------
{
    echo "== rustup == "; rustup --version
    echo "== active toolchain == "; rustup show active-toolchain
    echo "== rustc == "; rustc --version
    echo "== cargo == "; cargo --version
    echo "== systemd == "; systemctl --version | head -1 || true
    echo "== dbus == "; dbus-daemon --version | head -1 || true
    echo "== wayland == "; pkg-config --modversion wayland-server wayland-client 2>&1 || true
    echo "== xkbcommon == "; pkg-config --modversion xkbcommon 2>&1 || true
    echo "== libdrm == "; pkg-config --modversion libdrm 2>&1 || true
    echo "== gbm == "; pkg-config --modversion gbm 2>&1 || true
    echo "== libinput == "; pkg-config --modversion libinput 2>&1 || true
    echo "== libseat == "; pkg-config --modversion libseat 2>&1 || true
    echo "== pixman == "; pkg-config --modversion pixman-1 2>&1 || true
    echo "== cjk font (zh) == "; fc-match -f '%{file}\n' ':lang=zh-cn' 2>&1 || true
} | tee "$LOG_DIR/system-deps.log"

# Package manifest for traceability
if command -v dpkg-query >/dev/null 2>&1; then
    dpkg-query -W -f='${Package}\t${Version}\t${Architecture}\n' \
        > "$LOG_DIR/packages.tsv" 2>/dev/null || true
    log "package manifest entries: $(wc -l < "$LOG_DIR/packages.tsv")"
fi

# 5. Build and test workspace with the pinned rustup toolchain --------------
log "cargo build/test in $REPO_ROOT/rust"
(
    set -euo pipefail
    cd "$REPO_ROOT/rust"
    # Explicitly keep the pinned toolchain in the child shell.
    export RUSTUP_HOME CARGO_HOME PATH RUSTUP_TOOLCHAIN
    echo "cargo from: $(command -v cargo)"
    cargo --version
    cargo build --workspace --bins --locked 2>&1 | tee "$LOG_DIR/cargo-build.log"
    cargo test --workspace --locked 2>&1 | tee "$LOG_DIR/cargo-test.log"
    cargo build --workspace --examples --locked 2>&1 | tee "$LOG_DIR/cargo-examples.log"
    {
        echo "== hash-wm =="; ldd target/debug/hash-wm
        echo "== hash-shell =="; ldd target/debug/hash-shell
        echo "== hashos-test-client =="; ldd target/debug/hashos-test-client
    } > "$LOG_DIR/ldd.log"
    if grep -q 'not found' "$LOG_DIR/ldd.log"; then
        log "missing runtime shared libraries:"
        grep 'not found' "$LOG_DIR/ldd.log" || true
        exit 1
    fi
)

log "hash-wm/hash-shell/hash-core/hash-theme compiled and tested on Debian 13 with rustc $RUST_TOOLCHAIN"
log "done $(date -u +%Y-%m-%dT%H:%M:%SZ)"
