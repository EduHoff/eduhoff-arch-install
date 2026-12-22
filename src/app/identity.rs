use std::ffi::OsStr;
use std::path::Path;

use anyhow::Result;

use crate::app::wizard::StepNav;
use crate::core::config::InstallConfig;
use crate::core::hardware::{self, HardwareReport};
use crate::sys::probe;
use crate::ui::browser::{self, BrowserOptions};
use crate::ui::prompts::{self, MenuOptions, MenuOutcome};
use crate::ui::{summary, theme};

const INSPECT_MOUNT: &str = "/tmp/eduhoff-inspect-home";

pub fn run(cfg: &mut InstallConfig, hw: &HardwareReport) -> Result<StepNav> {
    theme::print_section("3 / 6", "System Identity, Existing /home & Swap");

    match configure_existing_home(cfg)? {
        StepNav::Next => {}
        StepNav::Back => return Ok(StepNav::Back),
        StepNav::Exit => return Ok(StepNav::Exit),
    }

    let keymap = prompts::input_non_empty("Console keyboard layout (loadkeys)", &cfg.user.keymap)?;
    cfg.user.keymap = keymap;
    if cfg.dry_run {
        theme::print_dry_run(&format!("Would run loadkeys '{}'.", cfg.user.keymap));
    } else if let Err(err) = probe::load_keymap(&cfg.user.keymap) {
        theme::print_warn(&format!(
            "Could not apply loadkeys '{}': {err}",
            cfg.user.keymap
        ));
    } else {
        theme::print_ok(&format!("Loaded keymap '{}'.", cfg.user.keymap));
    }

    let default_user = cfg
        .user
        .existing_home_selected_dir
        .as_deref()
        .and_then(Path::file_name)
        .and_then(OsStr::to_str)
        .unwrap_or(&cfg.user.username)
        .to_string();

    cfg.user.username = prompts::input_non_empty("Username", &default_user)?;
    cfg.user.hostname = prompts::input_non_empty("Hostname", &cfg.user.hostname)?;
    cfg.user.timezone = prompts::input_non_empty("Timezone", &cfg.user.timezone)?;
    cfg.user.locale = prompts::input_non_empty("System locale", &cfg.user.locale)?;

    cfg.user.hibernation = prompts::confirm(
        "Enable hibernation support (increases recommended swap)?",
        false,
    )?;
    let suggested_swap = hardware::recommended_swap_mib(hw.ram_mib, cfg.user.hibernation);
    theme::print_info(&format!(
        "Red Hat recommendation for {} RAM (hibernation={}): {}",
        summary::format_mib(hw.ram_mib),
        cfg.user.hibernation,
        summary::format_mib(suggested_swap),
    ));
    cfg.user.swap_mib = prompts::input_size_mib(
        "Swap size (e.g. 8G, 8192M, 0 to disable swapfile)",
        suggested_swap,
    )?;

    cfg.user.user_password = prompts::input_password(
        &format!("Password for user '{}'", cfg.user.username),
        "Confirm user password",
    )?;

    cfg.user.same_root_password = prompts::confirm("Use the same password for root?", true)?;
    if cfg.user.same_root_password {
        cfg.user.root_password = cfg.user.user_password.clone();
    } else {
        cfg.user.root_password =
            prompts::input_password("Password for root", "Confirm root password")?;
    }

    theme::print_ok("Identity settings collected.");
    Ok(StepNav::Next)
}

fn configure_existing_home(cfg: &mut InstallConfig) -> Result<StepNav> {
    if !prompts::confirm(
        "Do you already have an existing /home partition you want to keep?",
        false,
    )? {
        cfg.user.existing_home_part = None;
        cfg.user.existing_home_selected_dir = None;
        return Ok(StepNav::Next);
    }

    loop {
        let devices = probe::list_block_devices()?;
        let partitions: Vec<_> = devices
            .iter()
            .flat_map(|d| d.children.iter())
            .filter(|p| !p.is_efi_partition())
            .collect();

        if partitions.is_empty() {
            theme::print_warn("No non-EFI partitions found to reuse as /home.");
            cfg.user.existing_home_part = None;
            return Ok(StepNav::Next);
        }

        let items: Vec<String> = partitions
            .iter()
            .copied()
            .map(summary::format_partition_label)
            .collect();
        match prompts::select_menu(
            "Select the existing /home partition:",
            &items,
            MenuOptions::default(),
        )? {
            MenuOutcome::Back => return Ok(StepNav::Back),
            MenuOutcome::Exit => return Ok(StepNav::Exit),
            MenuOutcome::Selected(idx) => {
                let Some(&part) = partitions.get(idx) else {
                    continue;
                };
                cfg.user.existing_home_part = Some(part.path.clone());
                theme::print_ok(&format!("Selected {} to be preserved as /home.", part.path));

                if prompts::confirm(
                    "Browse this partition read-only to pick your home folder?",
                    true,
                )? {
                    inspect_home_directory(cfg, &part.path)?;
                }
                return Ok(StepNav::Next);
            }
        }
    }
}

fn inspect_home_directory(cfg: &mut InstallConfig, part_path: &str) -> Result<()> {
    if cfg.dry_run {
        theme::print_dry_run(&format!(
            "Would mount {part_path} read-only at {INSPECT_MOUNT}. Browsing local /home instead."
        ));
        let start = Path::new("/home");
        let opts = BrowserOptions {
            root_limit: Some(start),
            ..Default::default()
        };
        if let Some(chosen) =
            browser::pick_directory("[DRY-RUN] Select existing home folder", start, opts)?
        {
            cfg.user.existing_home_selected_dir = Some(chosen.clone());
            theme::print_ok(&format!("Selected directory: {}", chosen.display()));
        }
        return Ok(());
    }

    let mount_path = Path::new(INSPECT_MOUNT);
    if let Err(err) = probe::mount_read_only(part_path, mount_path) {
        theme::print_warn(&format!(
            "Could not mount {part_path} read-only ({err}). Skipping home inspection."
        ));
        return Ok(());
    }

    let opts = BrowserOptions {
        root_limit: Some(mount_path),
        ..Default::default()
    };
    let pick_result = browser::pick_directory("Select existing home folder", mount_path, opts);
    if let Err(err) = probe::unmount_path(mount_path) {
        theme::print_warn(&format!(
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
            theme::print_ok(&format!("Selected home directory: {}", relative.display()));
            cfg.user.existing_home_selected_dir = Some(relative);
        }
        Ok(None) => {}
        Err(err) => theme::print_warn(&format!("Home directory inspection failed: {err}")),
    }

    Ok(())
}
