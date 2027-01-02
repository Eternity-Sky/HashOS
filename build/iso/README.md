# HashOS T1.4 Debian 13 live ISO

This directory contains the reproducible T1.4 live ISO pipeline. All ISO builds
and QEMU boot tests run in GitHub Actions (`.github/workflows/iso.yml`); no
build runs on the developer machine.

## Files

| Path | Purpose |
|---|---|
| `build-iso.sh` | Builds the hybrid BIOS+UEFI ISO inside a privileged `debian:trixie` container with live-build |
| `qemu-test.sh` | Boots the ISO in QEMU (TCG, no KVM) in `bios` or `uefi` mode and checks serial markers |
| `../../config/live-build/auto/config` | live-build options (trixie, amd64, iso-hybrid, syslinux + grub-efi, bootappend) |
| `../../config/live-build/package-lists/hashos-desktop.list.chroot` | Explicit package list |
| `../../config/live-build/hooks/normal/0100-hashos-config.chroot` | Locale, timezone, hostname, service enablement (runtime dirs, greetd, verify) |
| `../../config/live-build/includes.chroot/` | greetd config, `hashos-runtime-dirs.service`, HashWM + HashShell session, debug fallback session, verification probe, systemd units |

## Local syntax checks

```sh
bash -n build/iso/build-iso.sh
bash -n build/iso/qemu-test.sh
sh -n config/live-build/auto/config
bash -n config/live-build/includes.chroot/usr/local/bin/hashos-verify
```

## CI pipeline

1. `build-iso` runs `docker run --privileged debian:trixie bash build/iso/build-iso.sh build-logs/iso`.
2. Artifacts: `hashos-iso-<sha>` contains the ISO, `SHA256SUMS`, `packages.tsv`, `metrics.txt` and build logs.
3. `qemu-test` verifies the ISO checksum, then runs `qemu-test.sh` in BIOS mode and UEFI mode (OVMF).
4. Artifact `qemu-test-<sha>` contains serial logs, screenshots, per-mode metrics and reports.

## Boot verification markers

The in-guest `hashos-verify.service` writes these markers to the serial console:

- `HASHOS_SESSION_BEGIN`, `HASHOS_RUNTIME_DIRS_OK`, `HASHOS_WM_STARTED`,
  `HASHOS_WAYLAND_READY`, `HASHOS_SHELL_STARTED`, `HASHOS_PANEL_READY`
  (written by `hashos-session` and echoed to serial by `hashos-verify`)
- `HASHOS_WM_BACKEND=drm|headless`, `HASHOS_DRM_BACKEND_VALIDATED=yes|no`
- `HASHOS_VERIFY_BEGIN`
- `CHECK <name>=PASS|FAIL` for runtime dirs (`/run/hashos`, `/var/log/hashos`
  owner/mode/writable), OS (trixie), systemd, D-Bus, NetworkManager, greetd,
  network, HashWM process/socket/status/window, HashShell process/status/panel/
  background layers, CJK font and glyph coverage, WirePlumber, PipeWire,
  Wayland socket, Xwayland, fcitx5, live user and locale
- `HASHOS_DIAG_CATEGORY=<reason>` and log dumps on failure
- `HASHOS_*` metrics (kernel, hostname, IP, NM state, Wayland display, session,
  package count, memory, uptime)
- `HASHOS_VERIFY_RESULT=...` and `HASHOS_VERIFY_OK` or `HASHOS_VERIFY_FAIL`

`qemu-test.sh` exits 0 only when `HASHOS_VERIFY_OK` appears within
`QEMU_BOOT_TIMEOUT` seconds (default `480`, i.e. 8 minutes). This marker is
only emitted after the full desktop chain (runtime dirs, HashWM, Wayland
socket, HashShell, panel/background layers, CJK glyphs) is verified. On failure
it prints the serial log tail; the full serial log (including session, HashWM
and HashShell logs) is kept in the QEMU artifact. The report records the
HashWM backend: a `headless` result is an explicit fallback and does not count
as DRM/KMS hardware validation. Set `HASHOS_WM_BACKEND=headless` in the session
environment for an explicit headless test.

## Default session

The default greetd session runs `/usr/local/bin/hashos-session` as user
`hashos`. It starts HashWM (`--backend auto`, DRM/KMS + libinput with a
headless fallback only when no DRM device exists) and HashShell (panel,
background, launcher) on the Wayland socket `wayland-hashos`, then opens a
`hashos-test-client` welcome window. `cage` + `foot` remain only in the debug
fallback `/usr/local/bin/hashos-debug-session` and are not used by the
normal desktop session.

## Notes and limits

- The boot menu waits for Enter. `qemu-test.sh` sends `sendkey ret` through the
  QEMU monitor; on real hardware press Enter or wait at the menu.
- QEMU uses TCG (software emulation), so boot times and memory use are not
  representative of real hardware.
- The ISO is unsigned; no long-term GPG keys are used in CI.
- `linux-image-amd64` and other packages come from Debian 13 (trixie) mirrors;
  exact versions are in `packages.tsv` and `build.log` in the artifact.
