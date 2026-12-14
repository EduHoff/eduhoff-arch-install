use std::ffi::OsStr;
use std::path::Path;

use anyhow::Result;

use crate::app::wizard::StepNav;
use crate::core::config::InstallConfig;
use crate::core::hardware::{HardwareReport, recommended_swap_mib};
use crate::sys::exe::{command_exists, open_manual_shell, pick_directory_with_yazi};
use crate::sys::probe::{list_block_devices, load_keymap, mount_read_only, unmount_path};
use crate::ui::prompts::{
    MenuOutcome, confirm, input_non_empty, input_password, input_u64, select_menu,
};
use crate::ui::summary::format_partition_label;
use crate::ui::theme::{print_info, print_ok, print_section, print_warn};

const INSPECT_MOUNT: &str = "/tmp/eduhoff-inspect-home";

pub fn run(cfg: &mut InstallConfig, hw: &HardwareReport) -> Result<StepNav> {
    print_section("3 / 6", "System Identity, Existing /home & Swap");

    if configure_existing_home(cfg)? == StepNav::Back {
        return Ok(StepNav::Back);
    }

    let keymap = input_non_empty("Console keyboard layout (loadkeys)", &cfg.user.keymap)?;
    cfg.user.keymap = keymap;
    if !cfg.dry_run {
        if let Err(err) = load_keymap(&cfg.user.keymap) {
            print_warn(&format!(
                "Could not apply loadkeys '{}': {err}",
                cfg.user.keymap
            ));
        } else {
            print_ok(&format!("Loaded keymap '{}'.", cfg.user.keymap));
        }
    }

    let default_user = cfg
        .user
        .existing_home_selected_dir
        .as_deref()
        .and_then(Path::file_name)
        .and_then(OsStr::to_str)
        .unwrap_or(&cfg.user.username)
        .to_string();

    cfg.user.username = input_non_empty("Username", &default_user)?;
    cfg.user.hostname = input_non_empty("Hostname", &cfg.user.hostname)?;
    cfg.user.timezone = input_non_empty("Timezone", &cfg.user.timezone)?;
    cfg.user.locale = input_non_empty("System locale", &cfg.user.locale)?;

    cfg.user.hibernation = confirm(
        "Enable hibernation support (increases recommended swap)?",
        false,
    )?;
    let suggested_swap = recommended_swap_mib(hw.ram_mib, cfg.user.hibernation);
    print_info(&format!(
        "Red Hat recommendation for {} MiB RAM (hibernation={}): {suggested_swap} MiB",
        hw.ram_mib, cfg.user.hibernation
    ));
    cfg.user.swap_mib = input_u64("Swap size in MiB (0 to disable swapfile)", suggested_swap)?;

    cfg.user.user_password = input_password(
        &format!("Password for user '{}'", cfg.user.username),
        "Confirm user password",
    )?;

    cfg.user.same_root_password = confirm("Use the same password for root?", true)?;
    if cfg.user.same_root_password {
        cfg.user.root_password = cfg.user.user_password.clone();
    } else {
        cfg.user.root_password = input_password("Password for root", "Confirm root password")?;
    }

    print_ok("Identity settings collected.");
    Ok(StepNav::Next)
}

fn configure_existing_home(cfg: &mut InstallConfig) -> Result<StepNav> {
    if !confirm(
        "Do you already have an existing /home partition you want to keep?",
        false,
    )? {
        cfg.user.existing_home_part = None;
        cfg.user.existing_home_selected_dir = None;
        return Ok(StepNav::Next);
    }

    loop {
        let devices = list_block_devices()?;
        let partitions: Vec<_> = devices
            .iter()
            .flat_map(|d| d.children.iter())
            .filter(|p| !p.is_efi_partition())
            .collect();

        if partitions.is_empty() {
            print_warn("No non-EFI partitions found to reuse as /home.");
            cfg.user.existing_home_part = None;
            return Ok(StepNav::Next);
        }

        let items: Vec<String> = partitions
            .iter()
            .copied()
            .map(format_partition_label)
            .collect();
        match select_menu("Select the existing /home partition:", &items, 0, true)? {
            MenuOutcome::Back => return Ok(StepNav::Back),
            MenuOutcome::ManualShell => open_manual_shell(None)?,
            MenuOutcome::Selected(idx) => {
                let Some(&part) = partitions.get(idx) else {
                    continue;
                };
                cfg.user.existing_home_part = Some(part.path.clone());
                print_ok(&format!("Selected {} to be preserved as /home.", part.path));

                if command_exists("yazi")
                    && confirm(
                        "Browse this partition read-only with Yazi to pick your home folder?",
                        true,
                    )?
                {
                    inspect_home_with_yazi(cfg, &part.path)?;
                }
                return Ok(StepNav::Next);
            }
        }
    }
}

fn inspect_home_with_yazi(cfg: &mut InstallConfig, part_path: &str) -> Result<()> {
    if cfg.dry_run {
        print_info(&format!(
            "[DRY-RUN] Would mount {part_path} read-only at {INSPECT_MOUNT} and launch yazi."
        ));
        if let Some(chosen) = pick_directory_with_yazi(Path::new("/home"))? {
            cfg.user.existing_home_selected_dir = Some(chosen.clone());
            print_ok(&format!("Selected directory: {}", chosen.display()));
        }
        return Ok(());
    }

    let mount_path = Path::new(INSPECT_MOUNT);
    if let Err(err) = mount_read_only(part_path, mount_path) {
        print_warn(&format!(
            "Could not mount {part_path} read-only ({err}). Skipping Yazi inspection."
        ));
        return Ok(());
    }

    let pick_result = pick_directory_with_yazi(mount_path);
    if let Err(err) = unmount_path(mount_path) {
        print_warn(&format!(
            "Failed to unmount {}: {err}",
            mount_path.display()
        ));
    }

    match pick_result {
        Ok(Some(chosen)) => {
            let relative = match chosen.strip_prefix(mount_path) {
                Ok(rel) => rel.to_path_buf(),
                Err(_) => chosen,
            };
            print_ok(&format!("Selected home directory: {}", relative.display()));
            cfg.user.existing_home_selected_dir = Some(relative);
        }
        Ok(None) => {}
        Err(err) => print_warn(&format!("Yazi inspection failed: {err}")),
    }

    Ok(())
}
