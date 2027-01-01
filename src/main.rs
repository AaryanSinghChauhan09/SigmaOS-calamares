#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! SigmaOS graphical system installer CLI (`sigmaos-calamares`).

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use sigmaos_calamares_lib::{
    build_execution_plan, detect_bootloader, ArmBoard, CalamaresError, DeviceTreeConfig,
    FilesystemType, InstallProfile,
};

fn print_usage() {
    println!(
        "sigmaos-calamares — SigmaOS graphical system installer framework\n\
         \n\
         USAGE:\n\
         \tsigmaos-calamares [--json] [--dry-run|--apply] <COMMAND> [OPTIONS]\n\
         \n\
         COMMANDS:\n\
         \tplan --disk </dev/vda> [--suite <trixie>] [--fs <ext4|btrfs>]\n\
         \t     [--user <name>] [--out-dir <dir>]\n\
         \t     [--dtb <name.dtb>] [--dt-overlays <a,b>] [--dt-args <arg1 arg2>]\n\
         \t     [--dt-root <path>]   (override device-tree root for testing)\n\
         \tdetect-board              detect current ARM board via device-tree\n\
         \t--help"
    );
}

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

fn flag_value(args: &[String], flag: &str) -> Option<String> {
    let mut i = 0;
    while i + 1 < args.len() {
        if args[i] == flag {
            return Some(args[i + 1].clone());
        }
        i += 1;
    }
    None
}

fn run(args: &[String]) -> Result<String, CalamaresError> {
    let mut json_mode = false;
    let mut dry_run = true;
    let mut no_luks = false;
    let mut pos: Vec<String> = Vec::new();

    for a in args {
        match a.as_str() {
            "--json" => json_mode = true,
            "--dry-run" => dry_run = true,
            "--apply" => dry_run = false,
            "--no-luks" => no_luks = true,
            "-h" | "--help" => {
                print_usage();
                return Ok(String::new());
            }
            _ => pos.push(a.clone()),
        }
    }

    if pos.is_empty() {
        print_usage();
        return Ok(String::new());
    }

    let cmd = pos[0].as_str();
    let rest = &pos[1..];

    match cmd {
        "plan" => {
            let disk = flag_value(rest, "--disk")
                .ok_or_else(|| CalamaresError::Validation("missing --disk".into()))?;
            let suite = flag_value(rest, "--suite").unwrap_or_else(|| "trixie".into());
            let fs_type =
                FilesystemType::parse(&flag_value(rest, "--fs").unwrap_or_else(|| "btrfs".into()))?;
            let username = flag_value(rest, "--user").unwrap_or_else(|| "sigmauser".into());
            let out_dir = flag_value(rest, "--out-dir").map(PathBuf::from);

            // ARM device-tree config: probe board, allow manual overrides.
            let dt_root = flag_value(rest, "--dt-root");
            let mut dt_cfg = dt_root
                .as_deref()
                .map(DeviceTreeConfig::probe_from_dt_root)
                .unwrap_or_else(DeviceTreeConfig::probe);
            // Manual overrides always win.
            if let Some(dtb) = flag_value(rest, "--dtb") {
                dt_cfg.dtb = dtb;
            }
            if let Some(overlays_str) = flag_value(rest, "--dt-overlays") {
                dt_cfg.overlays = overlays_str
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            if let Some(args_str) = flag_value(rest, "--dt-args") {
                dt_cfg.extra_args = args_str.split_whitespace().map(|s| s.to_string()).collect();
            }
            let device_tree = if dt_cfg.dtb.is_empty()
                && dt_cfg.overlays.is_empty()
                && dt_cfg.extra_args.is_empty()
            {
                None
            } else {
                Some(dt_cfg)
            };

            let profile = InstallProfile {
                disk: disk.clone(),
                suite,
                filesystem: fs_type,
                bootloader: detect_bootloader(&disk),
                encrypt_luks2: !no_luks,
                squashfs_path: "/run/live/medium/live/filesystem.squashfs".into(),
                locale: "en_US.UTF-8".into(),
                timezone: "UTC".into(),
                username,
                device_tree,
            };

            let plan = build_execution_plan(&profile, out_dir.as_deref(), dry_run)?;
            if json_mode {
                Ok(format!(
                    "{{\"status\":\"ok\",\"dry_run\":{},\"modules\":{},\"settings\":\"{}\"}}",
                    plan.dry_run,
                    plan.modules.len(),
                    json_escape(&plan.settings_conf)
                ))
            } else {
                Ok(format!(
                    "calamares plan (dry_run={}):\n{}",
                    plan.dry_run,
                    plan.modules.join("\n")
                ))
            }
        }
        "detect-board" => {
            let dt_root = flag_value(rest, "--dt-root");
            let board = dt_root
                .as_deref()
                .map(ArmBoard::detect_from_dt_root)
                .unwrap_or_else(ArmBoard::detect);
            match board {
                Some(b) => {
                    if json_mode {
                        Ok(format!(
                            "{{\"board\":\"{}\",\"dtb\":\"{}\",\"overlays\":{:?}}}",
                            b.display_name(),
                            b.dtb_name(),
                            b.default_overlays()
                        ))
                    } else {
                        Ok(format!(
                            "board: {}\ndtb: {}\noverlays: {}\nargs: {}",
                            b.display_name(),
                            b.dtb_name(),
                            b.default_overlays().join(", "),
                            b.default_cmdline_args().join(" ")
                        ))
                    }
                }
                None => {
                    if json_mode {
                        Ok("{\"board\":null}".to_string())
                    } else {
                        Ok("no ARM board detected (x86/UEFI system)".to_string())
                    }
                }
            }
        }
        other => Err(CalamaresError::Validation(format!(
            "unknown subcommand '{other}'"
        ))),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(out) => {
            if !out.is_empty() {
                println!("{out}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
