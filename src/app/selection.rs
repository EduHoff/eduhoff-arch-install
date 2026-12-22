use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use crate::app::wizard::StepNav;
use crate::core::config::{DotfilesSource, InstallConfig};
use crate::core::script::{self, ScriptEntry};
use crate::sys::sync::SyncOutcome;
use crate::sys::{exe, sync};
use crate::ui::browser::{self, BrowserOptions};
use crate::ui::prompts::{self, MenuOptions, MenuOutcome};
use crate::ui::theme;

fn short_sha(sha: &str) -> String {
    sha.chars().take(8).collect()
}

pub fn run(cfg: &mut InstallConfig) -> Result<StepNav> {
    theme::print_section("5 / 6", "Scripts Selection, Editing & Dotfiles");

    if cfg.scripts_work_dir.join("install/base.sh").is_file() {
        theme::print_info(&format!(
            "Reusing already staged scripts in {} (preserving any edits).",
            cfg.scripts_work_dir.display()
        ));
    } else if cfg.offline {
        if !cfg.scripts_source_dir.is_dir() {
            bail!(
                "Scripts directory '{}' not found. Pass --scripts-dir <PATH>.",
                cfg.scripts_source_dir.display()
            );
        }
        exe::copy_dir_all(&cfg.scripts_source_dir, &cfg.scripts_work_dir)?;
        theme::print_info(&format!(
            "Offline mode (--offline): staged local scripts from {} into {}",
            cfg.scripts_source_dir.display(),
            cfg.scripts_work_dir.display()
        ));
    } else {
        theme::print_info("Checking GitHub for updates to arch-setup/ scripts...");
        match sync::sync_scripts_from_github(&cfg.scripts_source_dir, &cfg.scripts_work_dir) {
            SyncOutcome::UpdatedFromGithub { old_sha, new_sha } => {
                let short_new = short_sha(&new_sha);
                let short_old = old_sha
                    .as_deref()
                    .map_or_else(|| "none".to_string(), short_sha);
                theme::print_ok(&format!(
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
                exe::copy_dir_all(&cfg.scripts_source_dir, &cfg.scripts_work_dir)?;
                theme::print_ok(&format!(
                    "Local ISO scripts are already up to date ({}). Staged in {}",
                    short_sha(&sha),
                    cfg.scripts_work_dir.display()
                ));
            }
            SyncOutcome::FallbackLocal { reason } => {
                theme::print_warn(&format!("{reason}. Using local ISO fallback scripts."));
                if !cfg.scripts_source_dir.is_dir() {
                    bail!(
                        "Fallback scripts directory '{}' not found. Pass --scripts-dir <PATH>.",
                        cfg.scripts_source_dir.display()
                    );
                }
                exe::copy_dir_all(&cfg.scripts_source_dir, &cfg.scripts_work_dir)?;
                theme::print_ok(&format!(
                    "Staged local fallback scripts in {}",
                    cfg.scripts_work_dir.display()
                ));
            }
        }
    }

    if cfg.dry_run {
        theme::print_dry_run(&format!(
            "Scripts staged in {} for menu preview only. None will be executed.",
            cfg.scripts_work_dir.display()
        ));
    }

    let all_entries = script::discover_post_install_scripts(&cfg.scripts_work_dir)?;
    let (mandatory, optional): (Vec<ScriptEntry>, Vec<ScriptEntry>) =
        all_entries.into_iter().partition(|e| e.mandatory);

    if !mandatory.is_empty() {
        theme::print_info("Mandatory Phase 2 scripts (automatically included):");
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
                    if let Some(slot) = defaults.get_mut(idx) {
                        *slot = true;
                    }
                }

                let picked = prompts::multi_select(
                    "Select optional post-install scripts (Space to toggle, Enter to confirm):",
                    &opt_labels,
                    &defaults,
                )?;

                if picked.is_empty() {
                    theme::print_warn(
                        "No optional scripts selected (only mandatory Phase 2 scripts).",
                    );
                } else {
                    theme::print_info("Selected optional scripts:");
                    for &idx in &picked {
                        if let Some(entry) = optional.get(idx) {
                            println!("    - {}", entry.name);
                        }
                    }
                }

                let confirm_items = vec![
                    "Confirm script selection and continue".to_string(),
                    "Re-select optional scripts".to_string(),
                ];

                let opts = MenuOptions {
                    shell_cwd: Some(&cfg.scripts_work_dir),
                    ..Default::default()
                };

                match prompts::select_menu("Proceed with these scripts?", &confirm_items, opts)? {
                    MenuOutcome::Selected(0) => {
                        selected_optional_indices = picked;
                        sub_stage = 1;
                    }
                    MenuOutcome::Selected(1) => {
                        selected_optional_indices = picked;
                    }
                    MenuOutcome::Back => return Ok(StepNav::Back),
                    MenuOutcome::Exit => return Ok(StepNav::Exit),
                    MenuOutcome::Selected(_) => {}
                }
            }
            1 => match choose_dotfiles_source(cfg)? {
                StepNav::Next => {
                    let mut chosen_rel_paths: Vec<PathBuf> =
                        mandatory.iter().map(|m| m.rel_path.clone()).collect();
                    for &idx in &selected_optional_indices {
                        if let Some(entry) = optional.get(idx) {
                            chosen_rel_paths.push(entry.rel_path.clone());
                        }
                    }
                    if matches!(cfg.dotfiles, DotfilesSource::Skip) {
                        chosen_rel_paths.retain(|p| p != Path::new("install/dotfiles.sh"));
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
                StepNav::Exit => return Ok(StepNav::Exit),
            },
            _ => match review_and_edit_scripts(cfg)? {
                StepNav::Next => sub_stage = 3,
                StepNav::Back => sub_stage = 1,
                StepNav::Exit => return Ok(StepNav::Exit),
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
            "Select existing local dotfiles folder (browse / path)".to_string(),
            "Skip dotfiles setup".to_string(),
        ];

        match prompts::select_menu(
            "How should dotfiles be provisioned?",
            &options,
            MenuOptions::default(),
        )? {
            MenuOutcome::Back => return Ok(StepNav::Back),
            MenuOutcome::Exit => return Ok(StepNav::Exit),
            MenuOutcome::Selected(0) => {
                let url = prompts::input_non_empty("Dotfiles Git repository URL", &default_url)?;
                cfg.dotfiles = DotfilesSource::GitHub(url);
                return Ok(StepNav::Next);
            }
            MenuOutcome::Selected(1) => {
                let opts = BrowserOptions {
                    show_hidden: true,
                    allow_edit_files: !cfg.dry_run,
                    ..Default::default()
                };
                let Some(path) = browser::pick_directory(
                    "Select local dotfiles directory",
                    Path::new("/"),
                    opts,
                )?
                else {
                    continue;
                };

                theme::print_ok(&format!("Using local dotfiles: {}", path.display()));
                cfg.dotfiles = DotfilesSource::LocalPath(path);
                return Ok(StepNav::Next);
            }
            MenuOutcome::Selected(2) => {
                cfg.dotfiles = DotfilesSource::Skip;
                return Ok(StepNav::Next);
            }
            MenuOutcome::Selected(_) => {}
        }
    }
}

fn review_and_edit_scripts(cfg: &InstallConfig) -> Result<StepNav> {
    let review_prompt = if cfg.dry_run {
        "[DRY-RUN] Review or edit temporary .sh copies before simulation summary?"
    } else {
        "Review or manually edit any .sh script before installation?"
    };

    if !prompts::confirm(review_prompt, false)? {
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
        let done_label = if cfg.dry_run {
            "Done -> continue to simulation summary".to_string()
        } else {
            "Done editing -> continue to installation".to_string()
        };

        let mut labels = vec![done_label];

        for rel in &editable {
            labels.push(format!("Edit {}", rel.display()));
        }

        let opts = MenuOptions {
            shell_cwd: Some(&cfg.scripts_work_dir),
            ..Default::default()
        };

        match prompts::select_menu("Choose a script to edit in $EDITOR:", &labels, opts)? {
            MenuOutcome::Back => return Ok(StepNav::Back),
            MenuOutcome::Exit => return Ok(StepNav::Exit),
            MenuOutcome::Selected(0) => return Ok(StepNav::Next),
            MenuOutcome::Selected(idx) => {
                let Some(rel) = idx.checked_sub(1).and_then(|i| editable.get(i)) else {
                    continue;
                };
                let full_path = cfg.scripts_work_dir.join(rel);
                if full_path.is_file() {
                    exe::edit_file_in_editor(&full_path)?;
                } else {
                    theme::print_warn(&format!("File not found: {}", full_path.display()));
                }
            }
        }
    }
}
