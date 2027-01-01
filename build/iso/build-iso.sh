#!/bin/bash
# HashOS T1.3 Debian 13 live ISO build (runs inside Debian 13 / privileged container).
#
# Usage: build/iso/build-iso.sh [OUT_DIR]
# Outputs:
#   OUT_DIR/hashos-t1.3-amd64.iso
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
    ca-certificates git \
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
ISO_DST="$OUT_DIR/hashos-t1.3-amd64.iso"
cp "$ISO_SRC" "$ISO_DST"

( cd "$OUT_DIR" && sha256sum "hashos-t1.3-amd64.iso" > SHA256SUMS )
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
    echo "iso_name=hashos-t1.3-amd64.iso"
    echo "iso_bytes=$ISO_BYTES"
    echo "build_seconds=$BUILD_SECONDS"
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
