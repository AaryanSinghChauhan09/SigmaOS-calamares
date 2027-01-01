# SigmaOS-calamares

SigmaOS graphical system installer framework (partitioning, LUKS, timezone/locale/user setup, unpackfs, bootloader)

**Status:** Implemented · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `calamares`, `graphical-installer`, `unpackfs`, `partition-manager`
- **Depends on:** `SigmaOS-debian-installer`, `SigmaOS-live-build`
- **Test evidence:** `cargo test --offline (2 AAA integration tests: dry-run/apply settings.conf execution plan, floating-suite/root-user/traversal guards)`
- **Next milestone:** Add GTK4/Wayland GUI frontend over sigmaos_calamares_lib

## Overview

SigmaOS graphical system installer framework (`sigmaos-calamares`).

## Capabilities

- **Module Sequencing (`plan`):** Generates deterministic `settings.conf` and module plans (`partition` -> `unpackfs` -> `locale` -> `users` -> `bootloader`) supporting `btrfs`/`ext4` and LUKS2 encryption.
- **Safety Guards:** Enforces pinned suites (rejecting `stable`/`testing`), blocks `root` as initial user, rejects `..` path traversal, defaults to `--dry-run`, and supports `--apply` and `--json`.

## Verification

```sh
cargo fmt --check
cargo clippy --offline --all-targets -- -D warnings
cargo test --offline
```

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector & registry
- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet status & agent guide
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers

## Depends on

- [SigmaOS-debian-installer](https://github.com/AaryanSinghChauhan09/SigmaOS-debian-installer) — declared dependency
- [SigmaOS-live-build](https://github.com/AaryanSinghChauhan09/SigmaOS-live-build) — declared dependency

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-calamares)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
