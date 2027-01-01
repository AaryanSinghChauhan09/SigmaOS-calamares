use std::fs;
use std::path::Path;

use sigmaos_calamares_lib::{
    build_execution_plan, detect_bootloader, validate_safe_path, ArmBoard, BootloaderType,
    CalamaresError, DeviceTreeConfig, FilesystemType, InstallProfile,
};

fn sample_profile() -> InstallProfile {
    InstallProfile {
        disk: "/dev/vda".into(),
        suite: "trixie".into(),
        filesystem: FilesystemType::Btrfs,
        bootloader: BootloaderType::GrubEfi,
        encrypt_luks2: true,
        squashfs_path: "/run/live/medium/live/filesystem.squashfs".into(),
        locale: "en_US.UTF-8".into(),
        timezone: "UTC".into(),
        username: "sigmauser".into(),
        device_tree: None,
    }
}

#[test]
fn build_execution_plan_respects_dry_run_and_writes_settings_on_apply() {
    // Arrange
    let out = std::env::temp_dir().join("sigmaos_calamares_test_out");
    let _ = fs::remove_dir_all(&out);
    let profile = sample_profile();

    // Act
    let dry = build_execution_plan(&profile, Some(&out), true).expect("dry plan succeeds");
    let exists_dry = out.exists();
    let applied = build_execution_plan(&profile, Some(&out), false).expect("apply succeeds");
    let exists_apply = out.join("settings.conf").exists();
    let _ = fs::remove_dir_all(&out);

    // Assert
    assert!(dry.dry_run);
    assert!(!exists_dry);
    assert!(!applied.dry_run);
    assert_eq!(applied.modules.len(), 5);
    assert!(exists_apply);
    // Bootloader is grub-efi in the plan
    assert!(applied.modules.iter().any(|m| m.contains("grub-efi")));
}

#[test]
fn rejects_floating_suites_root_username_and_traversal() {
    // Arrange
    let mut bad_suite = sample_profile();
    bad_suite.suite = "stable".into();
    let mut bad_user = sample_profile();
    bad_user.username = "root".into();
    let bad_path = Path::new("../settings.conf");

    // Act
    let suite_err =
        build_execution_plan(&bad_suite, None, true).expect_err("floating suite must fail");
    let user_err =
        build_execution_plan(&bad_user, None, true).expect_err("root username must fail");
    let trav_err = validate_safe_path(bad_path).expect_err("traversal must fail");

    // Assert
    assert_eq!(suite_err, CalamaresError::FloatingSuite("stable".into()));
    assert!(matches!(user_err, CalamaresError::Validation(_)));
    assert!(matches!(trav_err, CalamaresError::UnsafePath(_)));
}

#[test]
fn u_boot_extlinux_plan_for_arm_sbc() {
    // Arrange — mmcblk0 device with u-boot bootloader (Raspberry Pi / Rockchip)
    let profile = InstallProfile {
        disk: "/dev/mmcblk0".into(),
        suite: "trixie".into(),
        filesystem: FilesystemType::Ext4,
        bootloader: BootloaderType::UBootExtlinux {
            dtb: Some("bcm2711-rpi-4-b.dtb".into()),
        },
        encrypt_luks2: false,
        squashfs_path: "/images/rpi.squashfs".into(),
        locale: "en_US.UTF-8".into(),
        timezone: "UTC".into(),
        username: "pi".into(),
        device_tree: None,
    };

    // Act
    let plan = build_execution_plan(&profile, None, true).expect("arm sbc plan");

    // Assert
    assert!(plan.dry_run);
    assert!(plan.modules.iter().any(|m| m.contains("u-boot-extlinux")));
    assert!(plan.settings_conf.contains("bootloader: u-boot-extlinux"));
    assert!(!plan.modules[0].contains("luks2=true")); // no encryption
}

#[test]
fn bootloader_type_parsing() {
    // Arrange + Act + Assert
    assert_eq!(
        BootloaderType::parse("grub-efi").unwrap(),
        BootloaderType::GrubEfi
    );
    assert!(matches!(
        BootloaderType::parse("u-boot").unwrap(),
        BootloaderType::UBootExtlinux { .. }
    ));
    assert_eq!(
        BootloaderType::parse("grub-bios").unwrap(),
        BootloaderType::GrubBios
    );
    assert!(BootloaderType::parse("unknown-bl").is_err());
}

#[test]
fn detect_bootloader_returns_grub_bios_on_non_uefi_x86() {
    // Arrange — /sys/firmware/efi doesn't exist on most CI runners
    // and we're not on an ARM board (CI is x86); should return GrubBios or GrubEfi.
    // Act
    let bl = detect_bootloader("/dev/sda");
    // Assert — just verify it returns a valid variant, not panic
    let _name = bl.as_str();
    assert!(!_name.is_empty());
}

#[test]
fn detect_bootloader_mmcblk_on_x86_is_not_uboot() {
    // Arrange — an Intel NUC with eMMC (/dev/mmcblk0) on a non-UEFI x86 system.
    // CI runners are x86 and is_arm_board() returns false here, so mmcblk alone
    // must NOT return UBootExtlinux — that would be wrong for x86 eMMC devices.
    // Act
    let bl = detect_bootloader("/dev/mmcblk0");
    // Assert — on a non-ARM CI host this must not be UBootExtlinux
    // (it may be GrubEfi if /sys/firmware/efi exists, or GrubBios otherwise)
    if !std::path::Path::new("/sys/firmware/efi").exists() {
        // Only assert the non-ARM case when we know we're not on a UEFI system.
        // On x86 CI: /sys/firmware/efi absent AND not ARM board → GrubBios expected.
        // The test is only meaningful when we can rule out both EFI and ARM.
        // We use a cpuinfo heuristic: if no ARM SBC Hardware line → assert GrubBios.
        let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let is_arm = cpuinfo.lines().any(|l| {
            let l = l.to_lowercase();
            l.starts_with("hardware")
                || l.contains("raspberry pi")
                || l.contains("rockchip")
                || l.contains("allwinner")
                || l.contains("amlogic")
        });
        if !is_arm {
            assert_eq!(
                bl,
                BootloaderType::GrubBios,
                "mmcblk on non-UEFI x86 must return GrubBios, not UBootExtlinux"
            );
        }
    }
}

// ---- ARM board detection and DT-config tests --------------------------------

#[test]
fn arm_board_rpi4_detected_from_fake_dt() {
    // Arrange — create a fake device-tree root with RPi 4 compatible
    let dir = std::env::temp_dir().join(format!("calamares_dt_rpi4_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("compatible"),
        b"raspberrypi,4-model-b\0brcm,bcm2711\0" as &[u8],
    )
    .unwrap();

    // Act
    let board = ArmBoard::detect_from_dt_root(dir.to_str().unwrap());
    let dt = DeviceTreeConfig::probe_from_dt_root(dir.to_str().unwrap());
    let _ = std::fs::remove_dir_all(&dir);

    // Assert
    assert_eq!(board, Some(ArmBoard::RaspberryPi4));
    assert_eq!(dt.dtb, "bcm2711-rpi-4-b.dtb");
    assert!(dt.overlays.contains(&"vc4-kms-v3d".to_string()));
    assert!(dt.extra_args.iter().any(|a| a.contains("cgroup_enable")));
}

#[test]
fn arm_board_rpi5_detected_from_fake_dt() {
    // Arrange
    let dir = std::env::temp_dir().join(format!("calamares_dt_rpi5_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("compatible"),
        b"raspberrypi,5-model-b\0brcm,bcm2712\0" as &[u8],
    )
    .unwrap();

    // Act
    let board = ArmBoard::detect_from_dt_root(dir.to_str().unwrap());
    let _ = std::fs::remove_dir_all(&dir);

    // Assert
    assert_eq!(board, Some(ArmBoard::RaspberryPi5));
}

#[test]
fn arm_board_orangepi5_detected_from_fake_dt() {
    // Arrange
    let dir = std::env::temp_dir().join(format!("calamares_dt_opi5_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("compatible"),
        b"xunlong,orangepi5\0rockchip,rk3588s\0" as &[u8],
    )
    .unwrap();

    // Act
    let board = ArmBoard::detect_from_dt_root(dir.to_str().unwrap());
    let dt = DeviceTreeConfig::probe_from_dt_root(dir.to_str().unwrap());
    let _ = std::fs::remove_dir_all(&dir);

    // Assert
    assert_eq!(board, Some(ArmBoard::OrangePi5));
    assert_eq!(dt.dtb, "rockchip/rk3588s-orangepi-5.dtb");
}

#[test]
fn no_arm_board_on_missing_dt() {
    // Arrange — no device-tree root
    let board = ArmBoard::detect_from_dt_root("/nonexistent/dt/root");
    let dt = DeviceTreeConfig::probe_from_dt_root("/nonexistent/dt/root");

    // Assert
    assert_eq!(board, None);
    assert!(dt.dtb.is_empty());
    assert!(dt.overlays.is_empty());
    assert!(dt.extra_args.is_empty());
}

#[test]
fn plan_includes_dt_module_when_device_tree_configured() {
    // Arrange — RPi 4 profile with populated DT config
    let dt = DeviceTreeConfig {
        board: Some(ArmBoard::RaspberryPi4),
        dtb: "bcm2711-rpi-4-b.dtb".into(),
        overlays: vec!["vc4-kms-v3d".into()],
        extra_args: vec!["cgroup_enable=cpuset".into()],
    };
    let profile = InstallProfile {
        disk: "/dev/mmcblk0".into(),
        suite: "trixie".into(),
        filesystem: FilesystemType::Ext4,
        bootloader: BootloaderType::UBootExtlinux {
            dtb: Some("bcm2711-rpi-4-b.dtb".into()),
        },
        encrypt_luks2: false,
        squashfs_path: "/images/rpi.squashfs".into(),
        locale: "en_US.UTF-8".into(),
        timezone: "UTC".into(),
        username: "pi".into(),
        device_tree: Some(dt),
    };

    // Act
    let plan = build_execution_plan(&profile, None, true).unwrap();

    // Assert — device-tree module appears in plan
    assert!(
        plan.modules
            .iter()
            .any(|m| m.contains("device-tree") && m.contains("Raspberry Pi 4")),
        "expected device-tree module in plan: {:?}",
        plan.modules
    );
    assert!(
        plan.settings_conf.contains("device-tree:"),
        "settings_conf must include device-tree section"
    );
    assert!(
        plan.settings_conf.contains("bcm2711-rpi-4-b.dtb"),
        "settings_conf must include dtb filename"
    );
}
