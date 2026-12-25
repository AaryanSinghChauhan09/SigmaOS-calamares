# SigmaOS-calamares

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
