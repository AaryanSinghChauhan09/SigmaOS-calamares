# SigmaOS-calamares — Gaps to Become a Complete Debian Linux Distribution Component

> **Component:** `SigmaOS-calamares` · **Language:** `rust` · **Declared Status:** `Implemented`
> **Description:** SigmaOS graphical system installer framework (partitioning, LUKS, timezone/locale/user setup, unpackfs, multi-bootloader: GRUB EFI, U-Boot/extlinux for ARM SBCs, GRUB BIOS)

## Current Debian-Track Readiness Snapshot

- **`.deb` Builder (`scripts/build-deb.sh` / `debian/control`):** Present
- **Registered in `SigmaOS-pkgs-deb` (`trixie-sigmaos`):** Yes
- **`debian/` Packaging Metadata:** Present
- **Tests (`tests/` or inline):** Present
- **CI Workflows (`.github/workflows/`):** Present
- **Wiki Staging (`wiki/Home.md`):** Present
- **Rust Memory Safety:** Enforced (`#![forbid(unsafe_code)]`)
- **Contract Provides:** `calamares`, `graphical-installer`, `unpackfs`, `partition-manager`, `arm-sbc-installer`, `u-boot-extlinux`, `arm-board-detection`, `device-tree-config`, `rpi4-installer`, `rpi5-installer`, `rockchip-installer`
- **Contract Depends On:** `SigmaOS-debian-installer`, `SigmaOS-live-build`
- **Next Declared Milestone:** Add GTK4/Wayland GUI frontend over sigmaos_calamares_lib; Rock5B/OrangePiZero2W detection expanded

## Gaps to Fill for Full Debian Distribution Parity

- [x] **Eliminate `unsafe` FFI/raw-pointer usage:** `#![forbid(unsafe_code)]` is already enforced at both crate roots (`src/lib.rs`, `src/main.rs`). No unsafe blocks in source — the stale gap entry is resolved.
- [x] **Clean-room `piuparts` & `autopkgtest` (DEP-8):** Added `debian/tests/control` (DEP-8 `Tests: smoke Depends: sigmaos-calamares`) and `debian/tests/smoke` (checks: binary present, `--help` exit 0, `detect-board` exit 0 on absent DT, dry-run plan with fake disk exits 0, `--json detect-board` emits JSON). Smoke verified locally.
- [ ] **Reproducible build & multiarch parity:** Verify deterministic output with pinned `SOURCE_DATE_EPOCH` and cross-build parity for both `amd64` and `arm64`.

## References

- [SigmaOS Debian Edition & Packaging Guide](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Debian-Edition-And-Packaging-Guide)
- [SigmaOS Debian & Derivatives Gap Analysis](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Debian-And-Derivatives-Gap-Analysis)
- [SigmaOS-pkgs-deb Overlay](https://github.com/AaryanSinghChauhan09/SigmaOS-pkgs-deb)
- [SigmaOS-ISO Live & Installer](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO)
