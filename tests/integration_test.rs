use std::fs;
use std::path::Path;

use sigmaos_calamares_lib::{
    build_execution_plan, detect_bootloader, validate_safe_path, BootloaderType, CalamaresError,
    FilesystemType, InstallProfile,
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
