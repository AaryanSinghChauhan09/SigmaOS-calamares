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
    // mmcblk (SD/eMMC) or /dev/sd on an ARM board → U-Boot.
    // The is_arm_board() guard applies to both: an Intel NUC with an eMMC
    // (/dev/mmcblk0) must still get GRUB BIOS, not U-Boot.
    if (disk.contains("mmcblk") || disk.contains("/dev/sd")) && is_arm_board() {
        return BootloaderType::UBootExtlinux { dtb: None };
    }
    BootloaderType::GrubBios
}

/// Known ARM SBC board profiles for device-tree configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArmBoard {
    /// Raspberry Pi 4 Model B (BCM2711).
    RaspberryPi4,
    /// Raspberry Pi 5 (BCM2712).
    RaspberryPi5,
    /// Orange Pi 5 (RK3588S).
    OrangePi5,
    /// Orange Pi Zero 2W (H616).
    OrangePiZero2W,
    /// Radxa Rock 5B (RK3588).
    Rock5B,
    /// Generic ARM board — best-effort profile.
    Generic,
}

impl ArmBoard {
    /// Detect the current board from `/proc/device-tree/compatible`.
    ///
    /// Returns `None` when not running on ARM (no DT).
    pub fn detect() -> Option<Self> {
        Self::detect_from_dt_root("/proc/device-tree")
    }

    /// Detect from a (possibly fake) device-tree root — for testing.
    pub fn detect_from_dt_root(dt_root: &str) -> Option<Self> {
        let compat_path = format!("{dt_root}/compatible");
        let bytes = std::fs::read(&compat_path).ok()?;
        // DT compatible is NUL-separated; convert to space-separated string.
        let compat: String = bytes
            .iter()
            .map(|&b| if b == 0 { ' ' } else { b as char })
            .collect();
        let compat = compat.to_lowercase();
        if compat.contains("raspberrypi,5-model") || compat.contains("brcm,bcm2712") {
            Some(Self::RaspberryPi5)
        } else if compat.contains("raspberrypi,4-model")
            || compat.contains("brcm,bcm2711")
            || compat.contains("brcm,bcm2835")
        {
            Some(Self::RaspberryPi4)
        } else if compat.contains("xunlong,orangepi5") || compat.contains("rockchip,rk3588s") {
            Some(Self::OrangePi5)
        } else if compat.contains("xunlong,orangepi-zero2w")
            || compat.contains("allwinner,sun50i-h616")
        {
            Some(Self::OrangePiZero2W)
        } else if compat.contains("radxa,rock-5b") || compat.contains("rockchip,rk3588") {
            Some(Self::Rock5B)
        } else if compat.contains("arm,") || !compat.trim().is_empty() {
            // Something ARM, but not a specifically known board.
            Some(Self::Generic)
        } else {
            None
        }
    }

    /// The primary DTB filename for this board (relative to `/boot/dtbs/`).
    pub fn dtb_name(&self) -> &'static str {
        match self {
            Self::RaspberryPi4 => "bcm2711-rpi-4-b.dtb",
            Self::RaspberryPi5 => "bcm2712-rpi-5-b.dtb",
            Self::OrangePi5 => "rockchip/rk3588s-orangepi-5.dtb",
            Self::OrangePiZero2W => "allwinner/sun50i-h616-orangepi-zero2w.dtb",
            Self::Rock5B => "rockchip/rk3588-rock-5b.dtb",
            Self::Generic => "",
        }
    }

    /// Default device-tree overlays for this board.
    pub fn default_overlays(&self) -> &'static [&'static str] {
        match self {
            Self::RaspberryPi4 => &["vc4-kms-v3d"],
            Self::RaspberryPi5 => &["vc4-kms-v3d-pi5"],
            Self::OrangePi5 => &[],
            Self::OrangePiZero2W => &[],
            Self::Rock5B => &[],
            Self::Generic => &[],
        }
    }

    /// Extra kernel cmdline args needed for first-boot on this board.
    pub fn default_cmdline_args(&self) -> &'static [&'static str] {
        match self {
            Self::RaspberryPi4 | Self::RaspberryPi5 => &[
                "cgroup_enable=cpuset",
                "cgroup_enable=memory",
                "cgroup_memory=1",
            ],
            Self::OrangePi5 | Self::Rock5B => &["earlycon"],
            Self::OrangePiZero2W => &["earlycon"],
            Self::Generic => &[],
        }
    }

    /// Human-readable board name.
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::RaspberryPi4 => "Raspberry Pi 4",
            Self::RaspberryPi5 => "Raspberry Pi 5",
            Self::OrangePi5 => "Orange Pi 5",
            Self::OrangePiZero2W => "Orange Pi Zero 2W",
            Self::Rock5B => "Radxa Rock 5B",
            Self::Generic => "Generic ARM SBC",
        }
    }
}

/// Device-tree configuration produced for an ARM install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceTreeConfig {
    /// Board profile (None if not ARM or not recognized).
    pub board: Option<ArmBoard>,
    /// Primary DTB filename.
    pub dtb: String,
    /// DT overlays to enable.
    pub overlays: Vec<String>,
    /// Extra kernel cmdline tokens.
    pub extra_args: Vec<String>,
}

impl DeviceTreeConfig {
    /// Probe the running system and build a config (may be empty on x86).
    pub fn probe() -> Self {
        Self::probe_from_dt_root("/proc/device-tree")
    }

    /// Probe from a (possibly fake) device-tree root — for testing.
    pub fn probe_from_dt_root(dt_root: &str) -> Self {
        let board = ArmBoard::detect_from_dt_root(dt_root);
        let dtb = board
            .as_ref()
            .map(|b| b.dtb_name().to_string())
            .unwrap_or_default();
        let overlays = board
            .as_ref()
            .map(|b| b.default_overlays().iter().map(|s| s.to_string()).collect())
            .unwrap_or_default();
        let extra_args = board
            .as_ref()
            .map(|b| {
                b.default_cmdline_args()
                    .iter()
                    .map(|s| s.to_string())
                    .collect()
            })
            .unwrap_or_default();
        Self {
            board,
            dtb,
            overlays,
            extra_args,
        }
    }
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
    /// ARM device-tree configuration (empty on x86/UEFI systems).
    pub device_tree: Option<DeviceTreeConfig>,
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

    let mut modules = vec![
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

    // Add device-tree module step when an ARM DT config is present.
    if let Some(ref dt) = profile.device_tree {
        if !dt.dtb.is_empty() || !dt.overlays.is_empty() || !dt.extra_args.is_empty() {
            let board_name = dt
                .board
                .as_ref()
                .map(|b| b.display_name())
                .unwrap_or("Generic ARM SBC");
            modules.push(format!(
                "device-tree: board={} dtb={} overlays=[{}] args=[{}]",
                board_name,
                dt.dtb,
                dt.overlays.join(","),
                dt.extra_args.join(" ")
            ));
        }
    }

    let dt_section = profile
        .device_tree
        .as_ref()
        .map(|dt| {
            format!(
                "device-tree:\n  dtb: {}\n  overlays: [{}]\n  extra-args: [{}]\n",
                dt.dtb,
                dt.overlays.join(", "),
                dt.extra_args.join(" "),
            )
        })
        .unwrap_or_default();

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
         {dt_sec}\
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
        user = profile.username,
        dt_sec = dt_section,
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
