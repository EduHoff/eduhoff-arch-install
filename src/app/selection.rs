use std::path::PathBuf;

use anyhow::{Result, bail};

use crate::app::wizard::StepNav;
use crate::core::config::{DotfilesSource, InstallConfig};
use crate::core::script::{ScriptEntry, discover_post_install_scripts};
use crate::sys::exe::{
    command_exists, copy_dir_all, edit_file_in_editor, open_manual_shell, pick_directory_with_yazi,
};
use crate::sys::sync::{SyncOutcome, sync_scripts_from_github};
use crate::ui::prompts::{MenuOutcome, confirm, input_non_empty, multi_select, select_menu};
use crate::ui::theme::{print_info, print_ok, print_section, print_warn};

fn short_sha(sha: &str) -> String {
    sha.chars().take(8).collect()
}

pub fn run(cfg: &mut InstallConfig) -> Result<StepNav> {
    print_section("5 / 6", "Scripts Selection, Editing & Dotfiles");

    if !cfg.scripts_work_dir.join("install/base.sh").is_file() {
        if cfg.offline {
            if !cfg.scripts_source_dir.is_dir() {
                bail!(
                    "Scripts directory '{}' not found. Pass --scripts-dir <PATH>.",
                    cfg.scripts_source_dir.display()
                );
            }
            copy_dir_all(&cfg.scripts_source_dir, &cfg.scripts_work_dir)?;
            print_info(&format!(
                "Offline mode (--offline): staged local scripts from {} into {}",
                cfg.scripts_source_dir.display(),
                cfg.scripts_work_dir.display()
            ));
        } else {
            print_info("Checking GitHub for updates to arch-setup/ scripts...");
            match sync_scripts_from_github(&cfg.scripts_source_dir, &cfg.scripts_work_dir) {
                SyncOutcome::UpdatedFromGithub { old_sha, new_sha } => {
                    let short_new = short_sha(&new_sha);
                    let short_old = old_sha
                        .as_deref()
                        .map(short_sha)
                        .unwrap_or_else(|| "none".to_string());
                    print_ok(&format!(
                        "Updated arch-setup/ from GitHub ({short_old} -> {short_new}) into {}",
                        cfg.scripts_work_dir.display()
                    ));
                }
                SyncOutcome::UpToDate { sha } => {
                    if !cfg.scripts_source_dir.is_dir() {
                        bail!(
                            "Scripts directory '{}' not found. Pass --scripts-dir <PATH>.",
                            cfg.scripts_source_dir.display()
                        );
                    }
                    copy_dir_all(&cfg.scripts_source_dir, &cfg.scripts_work_dir)?;
                    print_ok(&format!(
                        "Local ISO scripts are already up to date ({}). Staged in {}",
                        short_sha(&sha),
                        cfg.scripts_work_dir.display()
                    ));
                }
                SyncOutcome::FallbackLocal { reason } => {
                    print_warn(&format!("{reason}. Using local ISO fallback scripts."));
                    if !cfg.scripts_source_dir.is_dir() {
                        bail!(
                            "Fallback scripts directory '{}' not found. Pass --scripts-dir <PATH>.",
                            cfg.scripts_source_dir.display()
                        );
                    }
                    copy_dir_all(&cfg.scripts_source_dir, &cfg.scripts_work_dir)?;
                    print_ok(&format!(
                        "Staged local fallback scripts in {}",
                        cfg.scripts_work_dir.display()
                    ));
                }
            }
        }
    } else {
        print_info(&format!(
            "Reusing already staged scripts in {} (preserving any edits).",
            cfg.scripts_work_dir.display()
        ));
    }

    let all_entries = discover_post_install_scripts(&cfg.scripts_work_dir)?;
    let (mandatory, optional): (Vec<ScriptEntry>, Vec<ScriptEntry>) =
        all_entries.into_iter().partition(|e| e.mandatory);

    if !mandatory.is_empty() {
        print_info("Mandatory Phase 2 scripts (automatically included):");
        for m in &mandatory {
            println!("    - {}", m.name);
        }
    }

    let mut selected_optional_indices: Vec<usize> = Vec::new();
    let mut sub_stage: u8 = 0;

    while sub_stage < 3 {
        match sub_stage {
            0 => {
                if optional.is_empty() {
                    sub_stage = 1;
                    continue;
                }

                let opt_labels: Vec<String> = optional.iter().map(|e| e.name.clone()).collect();
                let mut defaults = vec![false; opt_labels.len()];
                for &idx in &selected_optional_indices {
                    if idx < defaults.len() {
                        defaults[idx] = true;
                    }
                }

                let picked = multi_select(
                    "Select optional post-install scripts (Space to toggle, Enter to confirm):",
                    &opt_labels,
                    &defaults,
                )?;

                if picked.is_empty() {
                    print_warn("No optional scripts selected (only mandatory Phase 2 scripts).");
                } else {
                    print_info("Selected optional scripts:");
                    for &idx in &picked {
                        println!("    - {}", optional[idx].name);
                    }
                }

                let confirm_items = vec![
                    "Confirm script selection and continue".to_string(),
                    "Re-select optional scripts".to_string(),
                ];
                match select_menu("Proceed with these scripts?", &confirm_items, 0, true)? {
                    MenuOutcome::Selected(0) => {
                        selected_optional_indices = picked;
                        sub_stage = 1;
                    }
                    MenuOutcome::Selected(1) => {
                        selected_optional_indices = picked;
                    }
                    MenuOutcome::Back => return Ok(StepNav::Back),
                    MenuOutcome::ManualShell => {
                        open_manual_shell(Some(&cfg.scripts_work_dir))?;
                    }
                    MenuOutcome::Selected(_) => {}
                }
            }
            1 => match choose_dotfiles_source(cfg)? {
                StepNav::Next => {
                    let mut chosen_rel_paths: Vec<PathBuf> =
                        mandatory.iter().map(|m| m.rel_path.clone()).collect();
                    for &idx in &selected_optional_indices {
                        chosen_rel_paths.push(optional[idx].rel_path.clone());
                    }
                    if matches!(cfg.dotfiles, DotfilesSource::Skip) {
                        chosen_rel_paths.retain(|p| p != &PathBuf::from("install/dotfiles.sh"));
                    }
                    cfg.selected_post_scripts = chosen_rel_paths;
                    sub_stage = 2;
                }
                StepNav::Back => {
                    if optional.is_empty() {
                        return Ok(StepNav::Back);
                    }
                    sub_stage = 0;
                }
            },
            _ => match review_and_edit_scripts(cfg)? {
                StepNav::Next => sub_stage = 3,
                StepNav::Back => sub_stage = 1,
            },
        }
    }

    Ok(StepNav::Next)
}

fn choose_dotfiles_source(cfg: &mut InstallConfig) -> Result<StepNav> {
    let default_url = match &cfg.dotfiles {
        DotfilesSource::GitHub(url) => url.clone(),
        _ => "https://github.com/EduHoff/eduhoff-dotfiles.git".to_string(),
    };

    loop {
        let options = vec![
            format!("Clone from GitHub ({default_url})"),
            "Select existing local dotfiles folder (Yazi / path)".to_string(),
            "Skip dotfiles setup".to_string(),
        ];

        match select_menu("How should dotfiles be provisioned?", &options, 0, true)? {
            MenuOutcome::Back => return Ok(StepNav::Back),
            MenuOutcome::ManualShell => {
                open_manual_shell(None)?;
                continue;
            }
            MenuOutcome::Selected(0) => {
                let url = input_non_empty("Dotfiles Git repository URL", &default_url)?;
                cfg.dotfiles = DotfilesSource::GitHub(url);
                return Ok(StepNav::Next);
            }
            MenuOutcome::Selected(1) => {
                let chosen = if command_exists("yazi")
                    && confirm("Browse for your dotfiles directory with Yazi?", true)?
                {
                    pick_directory_with_yazi(&PathBuf::from("/"))?
                } else {
                    None
                };

                let path = match chosen {
                    Some(p) => p,
                    None => PathBuf::from(input_non_empty(
                        "Enter full path to local dotfiles directory",
                        "/mnt",
                    )?),
                };

                if !path.is_dir() && !cfg.dry_run {
                    print_warn(&format!(
                        "'{}' does not exist or is not a directory.",
                        path.display()
                    ));
                    continue;
                }

                print_ok(&format!("Using local dotfiles: {}", path.display()));
                cfg.dotfiles = DotfilesSource::LocalPath(path);
                return Ok(StepNav::Next);
            }
            MenuOutcome::Selected(2) => {
                cfg.dotfiles = DotfilesSource::Skip;
                return Ok(StepNav::Next);
            }
            MenuOutcome::Selected(_) => continue,
        }
    }
}

fn review_and_edit_scripts(cfg: &InstallConfig) -> Result<StepNav> {
    if !confirm(
        "Review or manually edit any .sh script before installation?",
        false,
    )? {
        return Ok(StepNav::Next);
    }

    let mut editable: Vec<PathBuf> = vec![
        PathBuf::from("install/pacstrap.sh"),
        PathBuf::from("install/chroot.sh"),
    ];
    for p in &cfg.selected_post_scripts {
        if !editable.contains(p) {
            editable.push(p.clone());
        }
    }

    loop {
        let mut labels = vec!["Done editing -> continue to installation".to_string()];
        for rel in &editable {
            labels.push(format!("Edit {}", rel.display()));
        }

        match select_menu("Choose a script to edit in $EDITOR:", &labels, 0, true)? {
            MenuOutcome::Back => return Ok(StepNav::Back),
            MenuOutcome::ManualShell => {
                open_manual_shell(Some(&cfg.scripts_work_dir))?;
                continue;
            }
            MenuOutcome::Selected(0) => return Ok(StepNav::Next),
            MenuOutcome::Selected(idx) => {
                let rel = &editable[idx - 1];
                let full_path = cfg.scripts_work_dir.join(rel);
                if full_path.is_file() {
                    edit_file_in_editor(&full_path)?;
                } else {
                    print_warn(&format!("File not found: {}", full_path.display()));
                }
            }
        }
    }
}
