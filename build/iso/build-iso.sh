#!/bin/bash
# HashOS T1.4 Debian 13 live ISO build (runs inside Debian 13 / privileged container).
#
# Usage: build/iso/build-iso.sh [OUT_DIR]
# Outputs:
#   OUT_DIR/hashos-t1.4-amd64.iso
#   OUT_DIR/SHA256SUMS
#   OUT_DIR/packages.tsv        (full package manifest from the built chroot)
#   OUT_DIR/build.log, build-config.log
#   OUT_DIR/metrics.txt         (iso bytes, build seconds, package count, versions)
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${1:-$REPO_ROOT/build-logs/iso}"
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"

log() { printf '[build-iso] %s\n' "$*"; }

# 1. Environment check --------------------------------------------------------
[ -f /etc/os-release ] || { echo "missing /etc/os-release" >&2; exit 1; }
# shellcheck disable=SC1091
. /etc/os-release
log "host os: ${PRETTY_NAME:-unknown}"
if [ "${ID:-}" != "debian" ] || [ "${VERSION_CODENAME:-}" != "trixie" ]; then
    echo "build-iso.sh must run on Debian 13 (trixie); use the ISO workflow container" >&2
    exit 1
fi

export DEBIAN_FRONTEND=noninteractive

# 2. Build host dependencies --------------------------------------------------
log "installing live-build toolchain"
apt-get update > "$OUT_DIR/apt-update.log" 2>&1
apt-get install -y --no-install-recommends \
    live-build debootstrap xorriso squashfs-tools \
    syslinux syslinux-common isolinux extlinux syslinux-utils \
    grub-pc-bin grub-efi-amd64-bin grub-efi-amd64-signed shim-signed \
    mtools dosfstools cpio gzip xz-utils bzip2 file \
    ca-certificates git curl \
    build-essential pkg-config \
    libwayland-dev libxkbcommon-dev libinput-dev libudev-dev libdrm-dev \
    libseat-dev libpixman-1-dev libgbm-dev \
    > "$OUT_DIR/apt-install.log" 2>&1

log "live-build: $(lb --version 2>/dev/null | head -1 || echo unknown)"

# 3. Work directory with the repo live-build config ---------------------------
WORK="${HASHOS_ISO_WORKDIR:-/tmp/hashos-iso-work}"
rm -rf "$WORK"
mkdir -p "$WORK"
# live-build reads auto/config from the project root and hooks/includes/
# package-lists from config/. The repo keeps both under config/live-build/.
mkdir -p "$WORK/auto" "$WORK/config"
cp "$REPO_ROOT/config/live-build/auto/config" "$WORK/auto/config"
cp -a "$REPO_ROOT/config/live-build/hooks" "$WORK/config/"
cp -a "$REPO_ROOT/config/live-build/includes.chroot" "$WORK/config/"
cp -a "$REPO_ROOT/config/live-build/package-lists" "$WORK/config/"
chmod +x "$WORK/auto/config"
chmod +x "$WORK/config/hooks/normal/*.chroot" 2>/dev/null || true

# 3b. Build HashWM / HashShell release binaries inside the Debian 13 container --
# Use the same pinned rustup toolchain as CI (Debian 13's rustc 1.85 is too old
# for calloop 0.14 / wayland-protocols 0.32, which need Rust 1.86+).
RUST_TOOLCHAIN="${HASH_RUST_TOOLCHAIN:-1.101.0}"
export RUSTUP_HOME="${RUSTUP_HOME:-/root/.rustup}"
export CARGO_HOME="${CARGO_HOME:-/root/.cargo}"
export PATH="$CARGO_HOME/bin:$PATH"
log "installing Rust toolchain $RUST_TOOLCHAIN"
if ! command -v rustup >/dev/null 2>&1; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | \
        sh -s -- -y --profile minimal --default-toolchain "$RUST_TOOLCHAIN" \
        > "$OUT_DIR/rustup-install.log" 2>&1 || { log "rustup install failed"; cat "$OUT_DIR/rustup-install.log"; exit 1; }
else
    rustup toolchain install "$RUST_TOOLCHAIN" --profile minimal \
        >> "$OUT_DIR/rustup-install.log" 2>&1 || { log "rustup toolchain install failed"; cat "$OUT_DIR/rustup-install.log"; exit 1; }
fi
export RUSTUP_TOOLCHAIN="$RUST_TOOLCHAIN"
rustup default "$RUST_TOOLCHAIN" >> "$OUT_DIR/rustup-install.log" 2>&1 || true
log "rustc path: $(command -v rustc || echo missing)"
log "cargo path: $(command -v cargo || echo missing)"
log "rust: $(rustc --version 2>/dev/null || echo unknown)"
log "cargo: $(cargo --version 2>/dev/null || echo unknown)"
if ! rustc --version 2>/dev/null | grep -q "rustc $RUST_TOOLCHAIN "; then
    log "expected rustc $RUST_TOOLCHAIN, got $(rustc --version 2>/dev/null || echo unknown)"
    exit 1
fi
RUST_START=$(date +%s)
log "cargo build --release (hash-wm, hash-shell)"
if ! ( cd "$REPO_ROOT/rust" && cargo build --release --locked --bins -p hash-wm -p hash-shell ) \
    > "$OUT_DIR/rust-build.log" 2>&1; then
    log "rust build failed"
    tail -80 "$OUT_DIR/rust-build.log" || true
    exit 1
fi
RUST_SECONDS=$(( $(date +%s) - RUST_START ))
log "rust build done in ${RUST_SECONDS}s"
RUST_DEPS_LOG="$OUT_DIR/rust-ldd.log"
{
    echo "== hash-wm =="; ldd "$REPO_ROOT/rust/target/release/hash-wm"
    echo "== hash-shell =="; ldd "$REPO_ROOT/rust/target/release/hash-shell"
    echo "== hashos-test-client =="; ldd "$REPO_ROOT/rust/target/release/hashos-test-client"
} > "$RUST_DEPS_LOG" 2>&1 || true
if grep -q 'not found' "$RUST_DEPS_LOG"; then
    log "missing runtime shared libraries in release binaries:"
    grep 'not found' "$RUST_DEPS_LOG" || true
    exit 1
fi
BIN_STAGE="$WORK/config/includes.chroot/usr/local/bin"
mkdir -p "$BIN_STAGE"
for b in hash-wm hash-shell hashos-test-client; do
    cp "$REPO_ROOT/rust/target/release/$b" "$BIN_STAGE/$b"
    chmod 0755 "$BIN_STAGE/$b"
done

cd "$WORK"
START=$(date +%s)
log "lb config"
if ! lb config 2>&1 | tee "$OUT_DIR/build-config.log"; then
    log "lb config failed"
    exit 1
fi

log "lb build (this takes a while)"
if ! lb build 2>&1 | tee "$OUT_DIR/build.log"; then
    log "lb build failed"
    # keep partial diagnostics
    cp -f "$OUT_DIR/build.log" "$OUT_DIR/build-failed.log" || true
    exit 1
fi
END=$(date +%s)
BUILD_SECONDS=$((END - START))

# 4. Collect ISO, checksum, manifest -----------------------------------------
ISO_SRC="$(ls -1 "$WORK"/*.iso 2>/dev/null | head -1 || true)"
[ -n "$ISO_SRC" ] || { log "no ISO produced in $WORK"; ls -la "$WORK" || true; exit 1; }
ISO_DST="$OUT_DIR/hashos-t1.4-amd64.iso"
cp "$ISO_SRC" "$ISO_DST"

( cd "$OUT_DIR" && sha256sum "hashos-t1.4-amd64.iso" > SHA256SUMS )
ISO_BYTES=$(stat -c '%s' "$ISO_DST")

# Package manifest from the chroot dpkg database.
MANIFEST_OK=0
if [ -d "$WORK/chroot/var/lib/dpkg" ]; then
    if chroot "$WORK/chroot" dpkg-query -W -f='${Package}\t${Version}\t${Architecture}\n' \
        > "$OUT_DIR/packages.tsv" 2> "$OUT_DIR/packages.err"; then
        MANIFEST_OK=1
    fi
fi
if [ "$MANIFEST_OK" -ne 1 ]; then
    # Fallback: extract package/version pairs from dpkg status without chroot.
    awk '
        /^Package: / { p=$2 }
        /^Version: / { v=$2 }
        /^Architecture: / { a=$2 }
        /^$/ { if (p != "") { printf "%s\t%s\t%s\n", p, v, a; p="" } }
    ' "$WORK/chroot/var/lib/dpkg/status" > "$OUT_DIR/packages.tsv" || true
fi
PKG_COUNT=$(wc -l < "$OUT_DIR/packages.tsv" | tr -d ' ')

cp /etc/os-release "$OUT_DIR/build-host-os-release.txt" 2>/dev/null || true

{
    echo "host_os=${PRETTY_NAME:-unknown}"
    echo "live_build_version=$(lb --version 2>/dev/null | head -1 || echo unknown)"
    echo "iso_name=hashos-t1.4-amd64.iso"
    echo "iso_bytes=$ISO_BYTES"
    echo "build_seconds=$BUILD_SECONDS"
    echo "rust_build_seconds=$RUST_SECONDS"
    echo "rustc_version=$(rustc --version 2>/dev/null || echo unknown)"
    echo "package_count=$PKG_COUNT"
    echo "build_time_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "sha256=$(cut -d' ' -f1 "$OUT_DIR/SHA256SUMS")"
} > "$OUT_DIR/metrics.txt"

log "iso: $ISO_DST ($ISO_BYTES bytes)"
log "sha256: $(cut -d' ' -f1 "$OUT_DIR/SHA256SUMS")"
log "packages: $PKG_COUNT"
log "build seconds: $BUILD_SECONDS"

# 5. Cleanup work dir (container is ephemeral; keep mounted paths safe) --------
cd /
rm -rf "$WORK" 2>/dev/null || true
log "done"
