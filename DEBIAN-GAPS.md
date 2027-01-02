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

- [ ] **Eliminate `unsafe` FFI/raw-pointer usage:** Refactor `unsafe` blocks in `src/` to safe `std`/`rustix`/`nix` abstractions and enforce `#![forbid(unsafe_code)]` at crate roots.
- [ ] **Clean-room `piuparts` & `autopkgtest` (DEP-8):** Verify install -> upgrade -> purge lifecycle in a clean `debian:trixie` chroot (`piuparts`) and add `debian/tests/control` smoke tests.
- [ ] **Reproducible build & multiarch parity:** Verify deterministic output with pinned `SOURCE_DATE_EPOCH` and cross-build parity for both `amd64` and `arm64`.

## References

- [SigmaOS Debian Edition & Packaging Guide](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Debian-Edition-And-Packaging-Guide)
- [SigmaOS Debian & Derivatives Gap Analysis](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Debian-And-Derivatives-Gap-Analysis)
- [SigmaOS-pkgs-deb Overlay](https://github.com/AaryanSinghChauhan09/SigmaOS-pkgs-deb)
- [SigmaOS-ISO Live & Installer](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO)
