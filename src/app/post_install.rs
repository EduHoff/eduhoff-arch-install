use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::cli::{Cli, PostInstallArgs};
use crate::core::config::InstallConfig;
use crate::core::config::PostInstallManifest;
use crate::core::script;
use crate::sys::exe;
use crate::sys::runner;
use crate::ui::prompts;
use crate::ui::prompts::MenuOptions;
use crate::ui::prompts::MenuOutcome;
use crate::ui::theme;

struct LoadedManifest {
    manifest: PostInstallManifest,
    bundle_dir: PathBuf,
    manifest_path: Option<PathBuf>,
    is_already_done: bool,
}

fn load_manifest(cli: &Cli, args: &PostInstallArgs, home: &Path) -> Result<LoadedManifest> {
    match resolve_manifest_path(home, args.manifest.as_deref()) {
        Ok((manifest_path, is_already_done)) => {
            if is_already_done {
                theme::print_info(&format!(
                    "Using completed manifest at {}",
                    manifest_path.display()
                ));
            }

            let bundle_dir = manifest_path
                .parent()
                .context("Invalid manifest path")?
                .to_path_buf();

            let raw = fs::read_to_string(&manifest_path)
                .with_context(|| format!("Failed to read {}", manifest_path.display()))?;
            let manifest: PostInstallManifest =
                serde_json::from_str(&raw).context("Failed to parse post-install manifest.json")?;

            Ok(LoadedManifest {
                manifest,
                bundle_dir,
                manifest_path: Some(manifest_path),
                is_already_done,
            })
        }
        Err(_) if cli.dry_run && args.manifest.is_none() => build_dry_run_manifest(cli),
        Err(err) => Err(err),
    }
}

fn build_dry_run_manifest(cli: &Cli) -> Result<LoadedManifest> {
    let mut cfg = InstallConfig::from_cli(cli);
    let scripts_dir = cfg.scripts_source_dir.clone();

    if !scripts_dir.is_dir() {
        bail!(
            "No manifest found and scripts directory '{}' does not exist. Pass --scripts-dir <PATH>.",
            scripts_dir.display()
        );
    }

    if let Ok(user) = env::var("USER")
        && !user.is_empty()
    {
        cfg.user.username = user;
    }

    let entries = script::discover_post_install_scripts(&scripts_dir)?;
    cfg.selected_post_scripts = entries.into_iter().map(|e| e.rel_path).collect();

    let canonical = fs::canonicalize(&scripts_dir).unwrap_or(scripts_dir);
    let bundle_dir = canonical
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);

    theme::print_info(&format!(
        "No manifest found. Generated in-memory manifest with {} scripts from {}",
        cfg.selected_post_scripts.len(),
        canonical.display()
    ));

    Ok(LoadedManifest {
        manifest: cfg.to_post_install_manifest(),
        bundle_dir,
        manifest_path: None,
        is_already_done: false,
    })
}

pub fn run_with_cli(cli: &Cli, args: &PostInstallArgs) -> Result<()> {
    theme::print_banner(cli.dry_run);
    theme::print_section("PHASE 2", "Post-Install Setup (First Boot)");

    let home = PathBuf::from(env::var("HOME").context("HOME environment variable is not set")?);
    let LoadedManifest {
        manifest,
        bundle_dir,
        manifest_path,
        is_already_done,
    } = load_manifest(cli, args, &home)?;

    let filtered_scripts = filter_scripts(
        &manifest.scripts,
        args.from.as_deref(),
        args.only.as_deref(),
    )?;

    let effective_manifest = PostInstallManifest {
        username: manifest.username.clone(),
        dotfiles: manifest.dotfiles.clone(),
        scripts: filtered_scripts,
    };

    theme::print_info(&format!("User    : {}", effective_manifest.username));
    theme::print_info(&format!("Scripts : {}", effective_manifest.scripts.len()));
    for s in &effective_manifest.scripts {
        println!("    - {}", s.display());
    }
    println!();

    loop {
        let items = if cli.dry_run {
            vec![
                "Simulate scheduled post-install scripts now".to_string(),
                "Edit a script before running".to_string(),
                "Skip for now".to_string(),
            ]
        } else {
            vec![
                "Run scheduled post-install scripts now".to_string(),
                "Edit a script before running".to_string(),
                "Skip for now (keep hook for next login)".to_string(),
            ]
        };

        let opts = MenuOptions {
            allow_back: false,
            shell_cwd: Some(&bundle_dir),
            ..Default::default()
        };

        let menu_prompt = if cli.dry_run {
            "[DRY-RUN] Phase 2 actions:"
        } else {
            "Phase 2 actions:"
        };

        match prompts::select_menu(menu_prompt, &items, opts)? {
            MenuOutcome::Selected(0) => break,
            MenuOutcome::Selected(1) => {
                let script_labels: Vec<String> = effective_manifest
                    .scripts
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect();

                let opts = MenuOptions {
                    allow_shell: false,
                    allow_exit: false,
                    ..Default::default()
                };

                match prompts::select_menu("Select script to edit:", &script_labels, opts)? {
                    MenuOutcome::Selected(idx) => {
                        if let Some(rel_script) = effective_manifest.scripts.get(idx) {
                            let target = bundle_dir.join("arch-setup").join(rel_script);
                            if target.is_file() {
                                if cli.dry_run {
                                    theme::print_dry_run(&format!(
                                        "Would open {} in $EDITOR. Editing is skipped in simulation mode.",
                                        target.display()
                                    ));
                                } else {
                                    exe::edit_file_in_editor(&target)?;
                                }
                            }
                        }
                    }
                    MenuOutcome::Back => {}
                    MenuOutcome::Exit => unreachable!("Exit is not allowed"),
                }
            }
            MenuOutcome::Selected(2) => {
                if cli.dry_run {
                    theme::print_dry_run("Phase 2 simulation skipped.");
                } else {
                    theme::print_info(
                        "Post-install deferred. Run 'eduhoff-arch-install post-install' anytime.",
                    );
                }
                return Ok(());
            }
            MenuOutcome::Back => unreachable!("Back is not allowed"),
            MenuOutcome::Exit => {
                if cli.dry_run {
                    theme::print_dry_run("Exiting simulation.");
                } else {
                    theme::print_info("Exiting installer.");
                }
                return Ok(());
            }
            MenuOutcome::Selected(_) => {}
        }
    }

    runner::run_phase2_scripts(&effective_manifest, &bundle_dir, cli.dry_run)?;

    if cli.dry_run {
        theme::print_ok("Phase 2 simulation finished.");
    } else if args.only.is_some() {
        theme::print_ok("Single-script run (--only) completed. Manifest and hook were preserved.");
    } else if is_already_done {
        theme::print_ok("Re-run from manifest.done.json completed.");
    } else if let Some(manifest_path) = &manifest_path {
        cleanup_postinstall_hook(&home, manifest_path);
        theme::print_ok("Post-install completed and first-login hook removed.");
        if prompts::confirm(
            "Reboot now to apply all desktop/group/service changes?",
            true,
        )? {
            match Command::new("systemctl").arg("reboot").status() {
                Ok(status) if status.success() => {}
                Ok(status) => theme::print_warn(&format!(
                    "systemctl reboot exited with {status}; please reboot manually."
                )),
                Err(err) => theme::print_warn(&format!(
                    "Failed to run systemctl reboot ({err}); please reboot manually."
                )),
            }
        }
    }
    Ok(())
}

fn resolve_manifest_path(home: &Path, explicit: Option<&Path>) -> Result<(PathBuf, bool)> {
    if let Some(path) = explicit {
        if !path.is_file() {
            bail!("Post-install manifest not found at {}.", path.display());
        }
        let is_done = path.file_name().and_then(|n| n.to_str()) == Some("manifest.done.json");
        return Ok((path.to_path_buf(), is_done));
    }

    let primary = home.join(".eduhoff-postinstall/manifest.json");
    if primary.is_file() {
        return Ok((primary, false));
    }

    let done = home.join(".eduhoff-postinstall/manifest.done.json");
    if done.is_file() {
        return Ok((done, true));
    }

    bail!(
        "Post-install manifest not found at {} (nor {}).",
        primary.display(),
        done.display()
    );
}

fn script_matches(path: &Path, query: &str) -> bool {
    path.to_string_lossy() == query || path.file_name().and_then(|n| n.to_str()) == Some(query)
}

fn filter_scripts(
    scripts: &[PathBuf],
    from: Option<&str>,
    only: Option<&str>,
) -> Result<Vec<PathBuf>> {
    if let Some(target) = only {
        let matched: Vec<PathBuf> = scripts
            .iter()
            .filter(|p| script_matches(p, target))
            .cloned()
            .collect();
        if matched.is_empty() {
            bail!(
                "Script '{target}' not found in manifest. Available: {}",
                format_script_list(scripts)
            );
        }
        return Ok(matched);
    }

    if let Some(target) = from {
        let Some(pos) = scripts.iter().position(|p| script_matches(p, target)) else {
            bail!(
                "Script '{target}' not found in manifest. Available: {}",
                format_script_list(scripts)
            );
        };
        return Ok(scripts.iter().skip(pos).cloned().collect());
    }

    Ok(scripts.to_vec())
}

fn format_script_list(scripts: &[PathBuf]) -> String {
    scripts
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn cleanup_postinstall_hook(home: &Path, manifest_path: &Path) {
    let done_path = manifest_path.with_file_name("manifest.done.json");
    if let Err(err) = fs::rename(manifest_path, &done_path) {
        theme::print_warn(&format!(
            "Could not rename {} to {}: {err}",
            manifest_path.display(),
            done_path.display()
        ));
    }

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
            theme::print_warn(&format!("Could not clean ~/.bash_profile hook: {err}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_scripts() -> Vec<PathBuf> {
        vec![
            PathBuf::from("install/base.sh"),
            PathBuf::from("install/dotfiles.sh"),
            PathBuf::from("apps/desktop.sh"),
            PathBuf::from("apps/cli.sh"),
        ]
    }

    #[test]
    fn filters_from_script_by_relative_path_or_filename() {
        let all = sample_scripts();

        let by_path = filter_scripts(&all, Some("apps/desktop.sh"), None)
            .expect("filtering from existing relative path must succeed");
        assert_eq!(
            by_path,
            vec![
                PathBuf::from("apps/desktop.sh"),
                PathBuf::from("apps/cli.sh")
            ]
        );

        let by_name = filter_scripts(&all, Some("desktop.sh"), None)
            .expect("filtering from existing filename must succeed");
        assert_eq!(by_name, by_path);
    }

    #[test]
    fn filters_only_single_script() {
        let all = sample_scripts();
        let res = filter_scripts(&all, None, Some("apps/desktop.sh"))
            .expect("filtering single existing script must succeed");
        assert_eq!(res, vec![PathBuf::from("apps/desktop.sh")]);
    }

    #[test]
    fn errors_when_requested_script_is_missing() {
        let all = sample_scripts();
        assert!(filter_scripts(&all, Some("apps/nonexistent.sh"), None).is_err());
        assert!(filter_scripts(&all, None, Some("apps/nonexistent.sh")).is_err());
    }
}
