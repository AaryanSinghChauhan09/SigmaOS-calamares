#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! SigmaOS graphical system installer framework (`SigmaOS-calamares`).
//!
//! Provides deterministic installer module sequencing (`partition`, `mount`,
//! `unpackfs`, `locale`, `users`, `bootloader`), hardware-readiness validation,
//! `..` path-traversal guards, pinned-suite enforcement, and `--dry-run`/`--apply`
//! installer execution plans.

use std::fs;
use std::path::{Component, Path};

use thiserror::Error;

/// Errors returned by `SigmaOS-calamares`.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CalamaresError {
    /// Input path contains `..` traversal.
    #[error("unsafe path rejected: {0}")]
    UnsafePath(String),

    /// Floating suite name (e.g. `stable`, `testing`) is disallowed.
    #[error("floating suite '{0}' is disallowed; use a pinned suite")]
    FloatingSuite(String),

    /// Validation or configuration error.
    #[error("installer validation error: {0}")]
    Validation(String),

    /// I/O error.
    #[error("I/O error: {0}")]
    Io(String),
}

/// Floating suite names rejected for reproducible installations.
pub const FLOATING_SUITES: &[&str] = &["stable", "testing", "oldstable", "oldoldstable"];

/// Supported filesystem formats for root partitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilesystemType {
    /// Ext4 journaling filesystem.
    Ext4,
    /// Btrfs with subvolume snapshot support (`@`, `@home`).
    Btrfs,
}

impl FilesystemType {
    /// Parse filesystem string (`ext4`, `btrfs`).
    pub fn parse(raw: &str) -> Result<Self, CalamaresError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ext4" => Ok(Self::Ext4),
            "btrfs" => Ok(Self::Btrfs),
            other => Err(CalamaresError::Validation(format!(
                "unsupported filesystem '{other}'"
            ))),
        }
    }

    /// Canonical string representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ext4 => "ext4",
            Self::Btrfs => "btrfs",
        }
    }
}

/// Bootloader type for the target device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BootloaderType {
    /// GRUB2 EFI + shim-signed (UEFI x86/arm64 laptops, desktops).
    GrubEfi,
    /// U-Boot + extlinux.conf (ARM SBCs, Raspberry Pi, Rockchip, etc.)
    UBootExtlinux {
        /// U-Boot DTB name (e.g. `bcm2711-rpi-4-b.dtb`).
        dtb: Option<String>,
    },
    /// GRUB2 BIOS legacy (older x86 PCs without UEFI).
    GrubBios,
}

impl BootloaderType {
    /// Parse bootloader string.
    pub fn parse(raw: &str) -> Result<Self, CalamaresError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "grub-efi" | "grub_efi" | "efi" => Ok(Self::GrubEfi),
            "u-boot" | "uboot" | "extlinux" | "u-boot-extlinux" => {
                Ok(Self::UBootExtlinux { dtb: None })
            }
            "grub-bios" | "grub_bios" | "bios" | "grub" => Ok(Self::GrubBios),
            other => Err(CalamaresError::Validation(format!(
                "unsupported bootloader '{other}'"
            ))),
        }
    }

    /// Canonical string representation.
    pub fn as_str(&self) -> &str {
        match self {
            Self::GrubEfi => "grub-efi",
            Self::UBootExtlinux { .. } => "u-boot-extlinux",
            Self::GrubBios => "grub-bios",
        }
    }

    /// Whether this bootloader requires an EFI System Partition.
    pub fn requires_esp(&self) -> bool {
        matches!(self, Self::GrubEfi)
    }

    /// Whether this bootloader is appropriate for ARM SBCs.
    pub fn is_arm_sbc(&self) -> bool {
        matches!(self, Self::UBootExtlinux { .. })
    }
}

/// Detect an appropriate bootloader for a block device path.
///
/// Checks `/sys/firmware/efi` for EFI, device path prefix for SD/eMMC
/// (typical of ARM SBCs), and falls back to GRUB BIOS.
pub fn detect_bootloader(disk: &str) -> BootloaderType {
    // UEFI system: prefer grub-efi regardless of device type.
    if std::path::Path::new("/sys/firmware/efi").exists() {
        return BootloaderType::GrubEfi;
    }
    // mmcblk or SD card devices are almost always ARM SBCs.
    if disk.contains("mmcblk") || disk.contains("/dev/sd") && is_arm_board() {
        return BootloaderType::UBootExtlinux { dtb: None };
    }
    BootloaderType::GrubBios
}

/// Heuristic: returns true when running on an ARM board (not a UEFI desktop).
fn is_arm_board() -> bool {
    // Check machine type from /proc/cpuinfo.
    if let Ok(info) = std::fs::read_to_string("/proc/cpuinfo") {
        // ARM SBCs typically report "Hardware" lines.
        return info.lines().any(|l| {
            let l = l.to_lowercase();
            l.starts_with("hardware")
                || l.contains("raspberry pi")
                || l.contains("rockchip")
                || l.contains("allwinner")
                || l.contains("amlogic")
        });
    }
    false
}

/// Calamares installation profile specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallProfile {
    /// Target block device (e.g. `/dev/nvme0n1` or `/dev/mmcblk0`).
    pub disk: String,
    /// Pinned distribution suite (e.g. `trixie`).
    pub suite: String,
    /// Root filesystem type.
    pub filesystem: FilesystemType,
    /// Bootloader type for the target device.
    pub bootloader: BootloaderType,
    /// Whether LUKS2 full-disk encryption is enabled.
    pub encrypt_luks2: bool,
    /// Squashfs image path (`unpackfs` source).
    pub squashfs_path: String,
    /// Target locale (e.g. `en_US.UTF-8`).
    pub locale: String,
    /// Target timezone (e.g. `UTC`).
    pub timezone: String,
    /// Non-root administrator username.
    pub username: String,
}

/// Structured Calamares job execution plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionPlan {
    /// Ordered Calamares module sequence.
    pub modules: Vec<String>,
    /// Rendered `settings.conf` YAML/TOML summary.
    pub settings_conf: String,
    /// Whether execution was skipped due to `--dry-run`.
    pub dry_run: bool,
}

/// Validate that a path contains no `..` traversal components.
pub fn validate_safe_path(path: &Path) -> Result<(), CalamaresError> {
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(CalamaresError::UnsafePath(path.display().to_string()));
        }
    }
    Ok(())
}

/// Validate a pinned suite name, rejecting floating suites.
pub fn validate_suite(suite: &str) -> Result<(), CalamaresError> {
    let trimmed = suite.trim();
    if trimmed.is_empty() {
        return Err(CalamaresError::Validation("suite cannot be empty".into()));
    }
    if FLOATING_SUITES.contains(&trimmed) {
        return Err(CalamaresError::FloatingSuite(trimmed.to_string()));
    }
    Ok(())
}

/// Validate an installation profile before generating a module plan.
pub fn validate_profile(profile: &InstallProfile) -> Result<(), CalamaresError> {
    if !profile.disk.starts_with("/dev/") || profile.disk.contains("..") || profile.disk.len() <= 5
    {
        return Err(CalamaresError::Validation(format!(
            "invalid block device '{}'",
            profile.disk
        )));
    }
    validate_suite(&profile.suite)?;
    validate_safe_path(Path::new(&profile.squashfs_path))?;
    let uname = profile.username.trim();
    if uname.is_empty()
        || uname == "root"
        || !uname
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
    {
        return Err(CalamaresError::Validation(format!(
            "invalid non-root username '{uname}'"
        )));
    }
    Ok(())
}

/// Build an ordered Calamares execution plan and optionally write `settings.conf` on `--apply`.
pub fn build_execution_plan(
    profile: &InstallProfile,
    out_dir: Option<&Path>,
    dry_run: bool,
) -> Result<ExecutionPlan, CalamaresError> {
    validate_profile(profile)?;
    if let Some(d) = out_dir {
        validate_safe_path(d)?;
    }

    let modules = vec![
        format!(
            "partition: {} ({}, luks2={})",
            profile.disk,
            profile.filesystem.as_str(),
            profile.encrypt_luks2
        ),
        format!("unpackfs: {}", profile.squashfs_path),
        format!("locale: {} / {}", profile.locale, profile.timezone),
        format!("users: create '{}' (sudo, no root login)", profile.username),
        format!("bootloader: {}", profile.bootloader.as_str()),
    ];

    let settings_conf = format!(
        "# SigmaOS Calamares settings.conf\n\
         modules-search: [ local ]\n\
         branding: sigmaos\n\
         suite: {suite}\n\
         disk: {disk}\n\
         filesystem: {fs}\n\
         bootloader: {bl}\n\
         encrypt-luks2: {luks}\n\
         squashfs: {sq}\n\
         locale: {loc}\n\
         timezone: {tz}\n\
         username: {user}\n\
         sequence:\n\
         - show: [ welcome, locale, keyboard, partition, users, summary ]\n\
         - exec: [ partition, mount, unpackfs, machineid, fstab, locale, users, bootloader, umount ]\n\
         - show: [ finished ]\n",
        suite = profile.suite,
        disk = profile.disk,
        fs = profile.filesystem.as_str(),
        bl = profile.bootloader.as_str(),
        luks = profile.encrypt_luks2,
        sq = profile.squashfs_path,
        loc = profile.locale,
        tz = profile.timezone,
        user = profile.username
    );

    if !dry_run {
        if let Some(dir) = out_dir {
            fs::create_dir_all(dir).map_err(|e| CalamaresError::Io(e.to_string()))?;
            fs::write(dir.join("settings.conf"), &settings_conf)
                .map_err(|e| CalamaresError::Io(e.to_string()))?;
        }
    }

    Ok(ExecutionPlan {
        modules,
        settings_conf,
        dry_run,
    })
}
