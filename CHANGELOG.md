# Changelog — SigmaOS-calamares

## Unreleased (Rolling)

### Added
- **ARM board detection** (`ArmBoard` enum): probes `/proc/device-tree/compatible`
  for Raspberry Pi 4/5 (BCM2711/BCM2712), Orange Pi 5 (RK3588S), Orange Pi Zero 2W
  (H616), Radxa Rock 5B (RK3588), and Generic ARM SBC; `detect_from_dt_root` allows
  offline/CI testing with a fake DT root.
- **`DeviceTreeConfig`** struct: per-board DTB filename, default DT overlays, and
  extra kernel cmdline args; emitted as a `device-tree:` section in `settings.conf`
  and a `device-tree:` step in the execution plan.
- `InstallProfile::device_tree` field (optional) — `None` on x86/UEFI systems.
- CLI: `detect-board [--dt-root <path>]` subcommand; `plan` now accepts
  `--dtb`, `--dt-overlays`, `--dt-args`, `--dt-root` for manual ARM DT overrides.
- 6 new integration tests: RPi4/RPi5/OrangePi5 fake-DT detection, no-DT fallback,
  plan-includes-dt-module; total 11 integration tests.

- Implemented `sigmaos_calamares_lib` and `sigmaos-calamares` CLI for module sequencing, `settings.conf` generation, and `--dry-run`/`--apply`/`--json` installation planning.
- Added 2 deterministic AAA integration tests in `tests/integration_test.rs`.
