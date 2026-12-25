# SigmaOS-calamares — Status, Connections & AI Agent Rules

> **Last Inspected:** 2026-12-25 · **License:** `GPL-3.0-or-later` · **Maturity:** `Implemented`

## 1. Current Working Status

- **Description:** SigmaOS graphical system installer framework (partitioning, LUKS, timezone/locale/user setup, unpackfs, bootloader)
- **Category / Domain:** `system` (Live Image, Installer, Preseed & First-Run Polish)
- **Primary Language:** `Rust` · **Source Files:** 2 (303 non-empty LOC) · **Dedicated Test Files:** 1
- **Rust Safety Guard (`#![forbid(unsafe_code)]`):** Yes

## 2. Connections

- **Provides:** `calamares`, `graphical-installer`, `unpackfs`, `partition-manager`
- **Depends On:** `SigmaOS-debian-installer`, `SigmaOS-live-build`

## 3. AI Agent Rules & Competitor Parity

- Read `.agents/skills/sigmaos-calamares-maintenance/SKILL.md` before making changes.
- **Comparable Open-Source OS Benchmarks:** Debian debian-installer/live-build/mmdebstrap, LMDE/Linux Mint welcome/mintstick/mintlocale, Ubuntu/Pop!_OS HWE & PipeWire, Tails ephemeral /run credentials, MX Linux live persistence.
- Follow SigmaOS engineering standards: no stubs, SigmaOS identity only, single `main` branch, zero hardcoded secrets, AAA + FIRST tests.
