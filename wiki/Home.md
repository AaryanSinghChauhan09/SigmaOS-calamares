# SigmaOS-calamares Wiki

`SigmaOS-calamares` is the SigmaOS graphical system installer framework (`sigmaos-calamares`).

## Implemented Features

- `plan`: Generates `settings.conf` and ordered module sequences (`partition`, `unpackfs`, `locale`, `users`, `bootloader`) with pinned-suite, non-root user, and path-traversal guards (`--dry-run` default, `--apply`, `--json`).

## Verification

- `cargo fmt --check`
- `cargo clippy --offline --all-targets -- -D warnings`
- `cargo test --offline` (`2/2` AAA integration tests passing)
