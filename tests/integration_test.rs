use std::fs;
use std::path::Path;

use sigmaos_calamares_lib::{
    build_execution_plan, validate_safe_path, CalamaresError, FilesystemType, InstallProfile,
};

fn sample_profile() -> InstallProfile {
    InstallProfile {
        disk: "/dev/vda".into(),
        suite: "trixie".into(),
        filesystem: FilesystemType::Btrfs,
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
