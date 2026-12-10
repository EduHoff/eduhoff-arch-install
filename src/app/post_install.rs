use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::core::config::{CliOptions, PostInstallManifest};
use crate::sys::exe::{edit_file_in_editor, open_manual_shell};
use crate::sys::runner::run_phase2_scripts;
use crate::ui::prompts::{MenuOutcome, confirm, select_menu};
use crate::ui::theme::{print_banner, print_info, print_ok, print_section, print_warn};

pub fn run(cli: &CliOptions) -> Result<()> {
    print_banner(cli.dry_run);
    print_section("PHASE 2", "Post-Install Setup (First Boot)");

    let home = PathBuf::from(env::var("HOME").context("HOME environment variable is not set")?);
    let manifest_path = cli
        .manifest_path
        .clone()
        .unwrap_or_else(|| home.join(".eduhoff-postinstall/manifest.json"));

    if !manifest_path.is_file() {
        bail!(
            "Post-install manifest not found at {}.",
            manifest_path.display()
        );
    }

    let bundle_dir = manifest_path
        .parent()
        .context("Invalid manifest path")?
        .to_path_buf();

    let raw = fs::read_to_string(&manifest_path)
        .with_context(|| format!("Failed to read {}", manifest_path.display()))?;
    let manifest: PostInstallManifest =
        serde_json::from_str(&raw).context("Failed to parse post-install manifest.json")?;

    print_info(&format!("User    : {}", manifest.username));
    print_info(&format!("Scripts : {}", manifest.scripts.len()));
    for s in &manifest.scripts {
        println!("    - {}", s.display());
    }
    println!();

    loop {
        let items = vec![
            "Run all scheduled post-install scripts now".to_string(),
            "Edit a script before running".to_string(),
            "Skip for now (keep hook for next login)".to_string(),
        ];

        match select_menu("Phase 2 actions:", &items, 0, false)? {
            MenuOutcome::Selected(0) => break,
            MenuOutcome::Selected(1) => {
                let script_labels: Vec<String> = manifest
                    .scripts
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect();
                if let MenuOutcome::Selected(idx) =
                    select_menu("Select script to edit:", &script_labels, 0, true)?
                {
                    let target = bundle_dir.join("arch-setup").join(&manifest.scripts[idx]);
                    if target.is_file() {
                        edit_file_in_editor(&target)?;
                    }
                }
            }
            MenuOutcome::Selected(2) | MenuOutcome::Back => {
                print_info(
                    "Post-install deferred. Run 'eduhoff-arch-install --post-install' anytime.",
                );
                return Ok(());
            }
            MenuOutcome::ManualShell => open_manual_shell(Some(&bundle_dir))?,
            MenuOutcome::Selected(_) => continue,
        }
    }

    run_phase2_scripts(&manifest, &bundle_dir, cli.dry_run)?;

    if !cli.dry_run {
        cleanup_postinstall_hook(&home, &manifest_path)?;
        print_ok("Post-install completed and first-login hook removed.");
        if confirm(
            "Reboot now to apply all desktop/group/service changes?",
            true,
        )? {
            let _ = std::process::Command::new("systemctl")
                .arg("reboot")
                .status();
        }
    } else {
        print_ok("[DRY-RUN] Phase 2 simulation finished.");
    }

    Ok(())
}

fn cleanup_postinstall_hook(home: &Path, manifest_path: &Path) -> Result<()> {
    let done_path = manifest_path.with_file_name("manifest.done.json");
    let _ = fs::rename(manifest_path, done_path);

    let bash_profile = home.join(".bash_profile");
    if let Ok(content) = fs::read_to_string(&bash_profile) {
        let mut cleaned = Vec::new();
        let mut inside_hook = false;

        for line in content.lines() {
            if line.contains("EDUHOFF_POSTINSTALL_HOOK") && !line.contains("END_") {
                inside_hook = true;
                continue;
            }
            if line.contains("END_EDUHOFF_POSTINSTALL_HOOK") {
                inside_hook = false;
                continue;
            }
            if !inside_hook {
                cleaned.push(line);
            }
        }

        if let Err(err) = fs::write(&bash_profile, format!("{}\n", cleaned.join("\n"))) {
            print_warn(&format!("Could not clean ~/.bash_profile hook: {err}"));
        }
    }

    Ok(())
}
