use std::env;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::app::tools::install_shell_assets;
use crate::core::config::{DotfilesSource, InstallConfig, PostInstallManifest};
use crate::core::hardware::HardwareReport;
use crate::sys::exe::{copy_dir_all, create_progress_bar, create_spinner, run_checked};
use crate::ui::theme::{self, print_warn};

pub fn run_pacstrap(cfg: &InstallConfig, hw: &HardwareReport) -> Result<()> {
    let script = cfg.scripts_work_dir.join("install/pacstrap.sh");
    let target_arg = format!("--target={}", cfg.target_mount.display());
    let cpu_arg = format!("--cpu={}", hw.cpu_vendor.as_pacstrap_arg());
    let gpu_arg = format!("--gpu={}", hw.gpu_vendor.as_pacstrap_arg());

    let mut args = vec![
        script.to_string_lossy().into_owned(),
        target_arg,
        cpu_arg,
        gpu_arg,
    ];
    if cfg.portable {
        args.push("--portable".to_string());
    }

    if cfg.dry_run {
        theme::print_dry_run(&format!("bash {}", args.join(" ")));
        return Ok(());
    }

    let spinner = create_spinner("Running pacstrap (installing base Arch Linux packages)...");
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let res = run_checked("bash", &arg_refs);
    spinner.finish_and_clear();
    res
}

pub fn run_chroot_setup(cfg: &InstallConfig, is_uefi: bool) -> Result<()> {
    let src_script = cfg.scripts_work_dir.join("install/chroot.sh");
    let root_pass = if cfg.user.same_root_password {
        &cfg.user.user_password
    } else {
        &cfg.user.root_password
    };
    let boot_mode = if is_uefi { "uefi" } else { "bios" };
    let bios_disk = cfg
        .disk_plan
        .as_ref()
        .and_then(|p| p.target_disks_to_wipe.first())
        .cloned()
        .unwrap_or_default();

    if cfg.dry_run {
        theme::print_dry_run(&format!(
            "arch-chroot {} /root/eduhoff-chroot.sh (USER={}, HOST={}, BOOT_MODE={}, BIOS_DISK={})",
            cfg.target_mount.display(),
            cfg.user.username,
            cfg.user.hostname,
            boot_mode,
            bios_disk
        ));
        return Ok(());
    }

    let chroot_script_in_target = cfg.target_mount.join("root/eduhoff-chroot.sh");
    fs::copy(&src_script, &chroot_script_in_target)
        .with_context(|| format!("Failed to copy {} into target", src_script.display()))?;
    fs::set_permissions(&chroot_script_in_target, fs::Permissions::from_mode(0o755))?;

    let status_res = Command::new("arch-chroot")
        .arg(&cfg.target_mount)
        .arg("/root/eduhoff-chroot.sh")
        .env("EDUHOFF_HOST", &cfg.user.hostname)
        .env("EDUHOFF_USER", &cfg.user.username)
        .env("EDUHOFF_KEYMAP", &cfg.user.keymap)
        .env("EDUHOFF_TIMEZONE", &cfg.user.timezone)
        .env("EDUHOFF_LOCALE", &cfg.user.locale)
        .env(
            "EDUHOFF_PORTABLE",
            if cfg.portable { "true" } else { "false" },
        )
        .env("EDUHOFF_BOOT_MODE", boot_mode)
        .env("EDUHOFF_BIOS_DISK", &bios_disk)
        .env("EDUHOFF_SWAP_MIB", cfg.user.swap_mib.to_string())
        .env("EDUHOFF_USER_PASS", &cfg.user.user_password)
        .env("EDUHOFF_ROOT_PASS", root_pass)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status();

    if let Err(err) = fs::remove_file(&chroot_script_in_target)
        && err.kind() != ErrorKind::NotFound
    {
        print_warn(&format!(
            "Could not remove temporary script {}: {err}",
            chroot_script_in_target.display()
        ));
    }

    let status = status_res.context("Failed to execute arch-chroot")?;
    if !status.success() {
        bail!("arch-chroot chroot.sh exited with status {status}");
    }

    if cfg.portable {
        apply_portable_flash_optimizations(&cfg.target_mount)?;
    }

    Ok(())
}

fn apply_portable_flash_optimizations(target_mount: &Path) -> Result<()> {
    let journald_dir = target_mount.join("etc/systemd/journald.conf.d");
    fs::create_dir_all(&journald_dir)?;
    fs::write(
        journald_dir.join("10-portable-volatile.conf"),
        "[Journal]\nStorage=volatile\nRuntimeMaxUse=64M\n",
    )?;

    let fstab_path = target_mount.join("etc/fstab");
    if fstab_path.is_file() {
        let mut fstab = OpenOptions::new().append(true).open(&fstab_path)?;
        writeln!(fstab, "tmpfs /tmp tmpfs defaults,noatime,mode=1777 0 0")?;
    }

    Ok(())
}

pub fn stage_phase2(cfg: &InstallConfig) -> Result<()> {
    let user_home_on_target = cfg.target_mount.join("home").join(&cfg.user.username);
    let post_dir = user_home_on_target.join(".eduhoff-postinstall");

    if cfg.dry_run {
        theme::print_dry_run(&format!(
            "Stage Phase 2 bundle into {} ({} scripts) and install man/completions under {}",
            post_dir.display(),
            cfg.selected_post_scripts.len(),
            cfg.target_mount.display()
        ));
        return Ok(());
    }

    fs::create_dir_all(&post_dir)?;
    copy_dir_all(&cfg.scripts_work_dir, &post_dir.join("arch-setup"))?;

    if let DotfilesSource::LocalPath(local_dotfiles) = &cfg.dotfiles
        && local_dotfiles.is_dir()
    {
        copy_dir_all(local_dotfiles, &user_home_on_target.join(".dotfiles"))?;
    }

    let manifest = cfg.to_post_install_manifest();
    let manifest_json = serde_json::to_string_pretty(&manifest)?;
    fs::write(post_dir.join("manifest.json"), manifest_json)?;

    if let Ok(current_bin) = env::current_exe() {
        let target_bin = cfg.target_mount.join("usr/local/bin/eduhoff-arch-install");
        if let Some(parent) = target_bin.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&current_bin, &target_bin)?;
        fs::set_permissions(&target_bin, fs::Permissions::from_mode(0o755))?;
    }

    install_shell_assets(&cfg.target_mount)?;
    match Command::new("arch-chroot")
        .arg(&cfg.target_mount)
        .args(["mandb", "-q"])
        .status()
    {
        Ok(status) if status.success() => {}
        Ok(status) => print_warn(&format!(
            "mandb exited with status {status}; man pages were still installed."
        )),
        Err(err) => print_warn(&format!(
            "Could not run mandb in chroot ({err}); man pages were still installed."
        )),
    }

    let bash_profile = user_home_on_target.join(".bash_profile");
    let existing_profile = fs::read_to_string(&bash_profile).unwrap_or_default();
    if !existing_profile.contains("EDUHOFF_POSTINSTALL_HOOK") {
        let hook = r#"
# --- EDUHOFF_POSTINSTALL_HOOK ---
if [[ -f "$HOME/.eduhoff-postinstall/manifest.json" && -z "${EDUHOFF_POSTINSTALL_RUNNING:-}" ]]; then
    export EDUHOFF_POSTINSTALL_RUNNING=1
    eduhoff-arch-install post-install
fi
# --- END_EDUHOFF_POSTINSTALL_HOOK ---
"#;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&bash_profile)?;
        file.write_all(hook.as_bytes())?;
    }
    let chown_target = format!("{}:users", cfg.user.username);
    let home_in_chroot = format!("/home/{}", cfg.user.username);
    run_checked(
        "arch-chroot",
        &[
            &cfg.target_mount.to_string_lossy(),
            "chown",
            "-R",
            &chown_target,
            &home_in_chroot,
        ],
    )?;

    Ok(())
}

pub fn run_phase2_scripts(
    manifest: &PostInstallManifest,
    bundle_dir: &Path,
    dry_run: bool,
) -> Result<()> {
    let scripts_root = bundle_dir.join("arch-setup");
    let pb = create_progress_bar(
        manifest.scripts.len() as u64,
        if dry_run {
            "Simulating Phase 2 setup scripts..."
        } else {
            "Running Phase 2 setup scripts..."
        },
    );

    for rel_script in &manifest.scripts {
        let full_path: PathBuf = scripts_root.join(rel_script);
        pb.set_message(format!("Running {}", rel_script.display()));

        if dry_run {
            pb.println(theme::format_dry_run(&format!(
                "bash {}",
                full_path.display()
            )));
            pb.inc(1);
            continue;
        }

        if !full_path.is_file() {
            pb.println(format!(
                "Warning: script {} not found, skipping.",
                full_path.display()
            ));
            pb.inc(1);
            continue;
        }

        let mut cmd = Command::new("bash");
        cmd.arg(&full_path)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());

        if let DotfilesSource::GitHub(url) = &manifest.dotfiles {
            cmd.env("EDUHOFF_DOTFILES_URL", url);
        }

        let status = cmd
            .status()
            .with_context(|| format!("Failed to run {}", full_path.display()))?;

        if !status.success() {
            pb.abandon_with_message(format!("Failed on {}", rel_script.display()));
            bail!(
                "Script {} exited with status {status}",
                rel_script.display()
            );
        }

        pb.inc(1);
    }

    if dry_run {
        pb.finish_with_message(theme::format_dry_run(
            "Phase 2 scripts simulated (none executed).",
        ));
    } else {
        pb.finish_with_message("All Phase 2 scripts completed.");
    }
    Ok(())
}
