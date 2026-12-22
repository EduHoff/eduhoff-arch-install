use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::cli::{AddArgs, Cli, UpdateArgs};
use crate::core::config;
use crate::core::config::DotfilesSource;
use crate::core::config::PostInstallManifest;
use crate::core::script;
use crate::core::script::ScriptEntry;
use crate::sys::runner;
use crate::sys::sync;
use crate::sys::sync::SyncOutcome;
use crate::ui::prompts;
use crate::ui::theme;

const DEFAULT_DOTFILES_URL: &str = "https://github.com/EduHoff/eduhoff-dotfiles.git";

fn short_sha(sha: &str) -> String {
    sha.chars().take(8).collect()
}

fn user_home() -> Result<PathBuf> {
    Ok(PathBuf::from(
        env::var("HOME").context("HOME environment variable is not set")?,
    ))
}

pub fn run_update(cli: &Cli, args: &UpdateArgs) -> Result<()> {
    theme::print_banner(cli.dry_run);
    theme::print_section("UPDATE", "Sync arch-setup/ Scripts & Dotfiles");

    let home = user_home()?;
    let bundle_dir = args
        .bundle_dir
        .clone()
        .unwrap_or_else(|| home.join(".eduhoff-postinstall"));
    let scripts_dir = bundle_dir.join("arch-setup");
    let dotfiles_dir = args
        .dotfiles_dir
        .clone()
        .unwrap_or_else(|| home.join(".dotfiles"));

    let both = !args.scripts && !args.dotfiles;
    let do_scripts = both || args.scripts;
    let do_dotfiles = both || args.dotfiles;

    if do_scripts {
        update_scripts_dir(&scripts_dir, cli.offline, cli.dry_run);
    }

    if do_dotfiles {
        let dotfiles_url = resolve_dotfiles_url(cli, &bundle_dir);
        update_dotfiles(
            &dotfiles_dir,
            &dotfiles_url,
            &scripts_dir,
            cli,
            args.no_apply,
        )?;
    }

    Ok(())
}

pub fn run_add(cli: &Cli, args: &AddArgs) -> Result<()> {
    theme::print_banner(cli.dry_run);
    theme::print_section("ADD", "Install Additional Scripts");

    let home = user_home()?;
    let bundle_dir = args
        .bundle_dir
        .clone()
        .unwrap_or_else(|| home.join(".eduhoff-postinstall"));
    let scripts_dir = bundle_dir.join("arch-setup");

    if args.update || (!scripts_dir.is_dir() && !cli.offline) {
        update_scripts_dir(&scripts_dir, cli.offline, cli.dry_run);
    }

    if !scripts_dir.is_dir() {
        bail!(
            "Local scripts directory not found at {}. Run 'eduhoff-arch-install update --scripts' first.",
            scripts_dir.display()
        );
    }

    let all_entries = script::discover_post_install_scripts(&scripts_dir)?;
    if all_entries.is_empty() {
        bail!("No scripts discovered in {}.", scripts_dir.display());
    }

    let (manifest_path, existing_manifest) = load_or_default_manifest(&bundle_dir, cli);

    let chosen_rel_paths = if args.scripts.is_empty() {
        pick_scripts_interactively(&all_entries, &existing_manifest.scripts, args.all)?
    } else {
        resolve_requested_scripts(&all_entries, &args.scripts)?
    };

    if chosen_rel_paths.is_empty() {
        theme::print_info("No scripts selected.");
        return Ok(());
    }

    theme::print_info("Scripts scheduled to run:");
    for rel in &chosen_rel_paths {
        println!("    - {}", rel.display());
    }
    println!();

    let confirm_prompt = if cli.dry_run {
        "[DRY-RUN] Simulate running the selected script(s) now?"
    } else {
        "Run the selected script(s) now?"
    };
    if args.scripts.is_empty() && !prompts::confirm(confirm_prompt, true)? {
        if cli.dry_run {
            theme::print_dry_run("Simulation aborted.");
        } else {
            theme::print_info("Aborted.");
        }
        return Ok(());
    }

    let run_manifest = PostInstallManifest {
        username: existing_manifest.username.clone(),
        dotfiles: existing_manifest.dotfiles.clone(),
        scripts: chosen_rel_paths.clone(),
    };

    runner::run_phase2_scripts(&run_manifest, &bundle_dir, cli.dry_run)?;

    if cli.dry_run {
        theme::print_dry_run("Simulation finished. Manifest was not modified.");
        return Ok(());
    }

    let mut updated_manifest = existing_manifest;
    updated_manifest.scripts =
        merge_installed_scripts(&updated_manifest.scripts, &chosen_rel_paths);

    if let Some(parent) = manifest_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&updated_manifest)?,
    )
    .with_context(|| format!("Failed to update {}", manifest_path.display()))?;

    theme::print_ok(&format!(
        "Installed {} script(s) and updated {}.",
        chosen_rel_paths.len(),
        manifest_path.display()
    ));

    Ok(())
}

fn update_scripts_dir(scripts_dir: &Path, offline: bool, dry_run: bool) {
    theme::print_info(&format!("Scripts directory: {}", scripts_dir.display()));

    if offline {
        theme::print_warn("Offline mode (--offline): skipping GitHub check for arch-setup/.");
        return;
    }

    if dry_run {
        theme::print_dry_run(&format!(
            "Would check GitHub tree SHA and update {} if newer.",
            scripts_dir.display()
        ));
        return;
    }

    match sync::sync_scripts_from_github(scripts_dir, scripts_dir) {
        SyncOutcome::UpToDate { sha } => {
            theme::print_ok(&format!(
                "arch-setup/ scripts are already up to date ({}).",
                short_sha(&sha)
            ));
        }
        SyncOutcome::UpdatedFromGithub { old_sha, new_sha } => {
            let old = old_sha
                .as_deref()
                .map_or_else(|| "none".to_string(), short_sha);
            theme::print_ok(&format!(
                "Updated arch-setup/ from GitHub ({old} -> {}) in {}.",
                short_sha(&new_sha),
                scripts_dir.display()
            ));
        }
        SyncOutcome::FallbackLocal { reason } => {
            theme::print_warn(&format!("{reason}. Keeping existing local scripts."));
        }
    }
}

fn update_dotfiles(
    dotfiles_dir: &Path,
    repo_url: &str,
    scripts_dir: &Path,
    cli: &Cli,
    no_apply: bool,
) -> Result<()> {
    theme::print_info(&format!("Dotfiles directory: {}", dotfiles_dir.display()));

    let mut should_apply = !no_apply;

    if dotfiles_dir.join(".git").is_dir() {
        let dirty_output = Command::new("git")
            .arg("-C")
            .arg(dotfiles_dir)
            .args(["status", "--porcelain"])
            .output()
            .context("Failed to inspect dotfiles git status")?;

        if !dirty_output.status.success() {
            bail!(
                "git status failed in {} ({})",
                dotfiles_dir.display(),
                dirty_output.status
            );
        }

        let dirty = String::from_utf8_lossy(&dirty_output.stdout);
        if !dirty.trim().is_empty() {
            theme::print_warn(&format!(
                "Uncommitted changes detected in {}; skipping git pull to avoid overwriting local work:",
                dotfiles_dir.display()
            ));
            for line in dirty.lines() {
                println!("    {line}");
            }

            if should_apply && !cli.dry_run {
                should_apply =
                    prompts::confirm("Re-apply local dotfiles with stow anyway?", false)?;
            }
        } else if cli.offline {
            theme::print_warn("Offline mode (--offline): skipping git pull for dotfiles.");
        } else if cli.dry_run {
            theme::print_dry_run(&format!("git -C {} pull --ff-only", dotfiles_dir.display()));
        } else {
            let status = Command::new("git")
                .arg("-C")
                .arg(dotfiles_dir)
                .args(["pull", "--ff-only"])
                .stdin(Stdio::inherit())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .status()
                .context("Failed to execute git pull")?;
            if !status.success() {
                bail!("git pull --ff-only failed in {}", dotfiles_dir.display());
            }
            theme::print_ok("Dotfiles repository updated.");
        }
    } else {
        if cli.offline {
            bail!(
                "Dotfiles repository not found at {} and --offline is set.",
                dotfiles_dir.display()
            );
        }

        if cli.dry_run {
            theme::print_dry_run(&format!("git clone {repo_url} {}", dotfiles_dir.display()));
        } else {
            let status = Command::new("git")
                .args(["clone", repo_url])
                .arg(dotfiles_dir)
                .stdin(Stdio::inherit())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .status()
                .context("Failed to execute git clone")?;
            if !status.success() {
                bail!("git clone for dotfiles exited with status {status}");
            }
            theme::print_ok("Cloned dotfiles repository.");
        }
    }

    if !should_apply {
        return Ok(());
    }

    let Some(dotfiles_script) = locate_dotfiles_script(scripts_dir, cli) else {
        theme::print_warn(
            "install/dotfiles.sh not found locally; skipped re-applying stow packages and system files.",
        );
        return Ok(());
    };

    if cli.dry_run {
        theme::print_dry_run(&format!("bash {}", dotfiles_script.display()));
        return Ok(());
    }

    theme::print_info(&format!("Applying {}", dotfiles_script.display()));
    let status = Command::new("bash")
        .arg(&dotfiles_script)
        .env("EDUHOFF_DOTFILES_URL", repo_url)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .with_context(|| format!("Failed to execute {}", dotfiles_script.display()))?;

    if !status.success() {
        bail!("{} exited with status {status}", dotfiles_script.display());
    }

    theme::print_ok("Dotfiles applied (stow links and _system files refreshed).");
    Ok(())
}

fn locate_dotfiles_script(scripts_dir: &Path, cli: &Cli) -> Option<PathBuf> {
    let primary = scripts_dir.join("install/dotfiles.sh");
    if primary.is_file() {
        return Some(primary);
    }

    let fallback_root = cli
        .scripts_dir
        .clone()
        .unwrap_or_else(config::default_scripts_dir);
    let fallback = fallback_root.join("install/dotfiles.sh");
    if fallback.is_file() {
        return Some(fallback);
    }

    None
}

fn resolve_dotfiles_url(cli: &Cli, bundle_dir: &Path) -> String {
    if let Some(url) = &cli.dotfiles_url {
        return url.clone();
    }

    let (_, manifest) = load_or_default_manifest(bundle_dir, cli);
    if let DotfilesSource::GitHub(url) = manifest.dotfiles {
        return url;
    }

    DEFAULT_DOTFILES_URL.to_string()
}

fn load_or_default_manifest(bundle_dir: &Path, cli: &Cli) -> (PathBuf, PostInstallManifest) {
    let done = bundle_dir.join("manifest.done.json");
    let pending = bundle_dir.join("manifest.json");

    for candidate in [&done, &pending] {
        if candidate.is_file()
            && let Ok(raw) = fs::read_to_string(candidate)
            && let Ok(parsed) = serde_json::from_str::<PostInstallManifest>(&raw)
        {
            return (candidate.clone(), parsed);
        }
    }

    let username = env::var("USER").unwrap_or_else(|_| "eduhoff".to_string());
    let dotfiles = match &cli.dotfiles_url {
        Some(url) => DotfilesSource::GitHub(url.clone()),
        None => DotfilesSource::default(),
    };

    (
        done,
        PostInstallManifest {
            username,
            dotfiles,
            scripts: Vec::new(),
        },
    )
}

fn pick_scripts_interactively(
    all_entries: &[ScriptEntry],
    installed: &[PathBuf],
    include_mandatory: bool,
) -> Result<Vec<PathBuf>> {
    let candidates: Vec<&ScriptEntry> = all_entries
        .iter()
        .filter(|e| include_mandatory || !e.mandatory)
        .collect();

    if candidates.is_empty() {
        return Ok(Vec::new());
    }

    let labels: Vec<String> = candidates
        .iter()
        .map(|entry| {
            if installed.contains(&entry.rel_path) {
                format!("{} [installed]", entry.name)
            } else {
                entry.name.clone()
            }
        })
        .collect();

    let defaults = vec![false; labels.len()];
    let picked = prompts::multi_select(
        "Select scripts to install/run (Space to toggle, Enter to confirm):",
        &labels,
        &defaults,
    )?;

    Ok(picked
        .into_iter()
        .filter_map(|idx| candidates.get(idx).map(|entry| entry.rel_path.clone()))
        .collect())
}

fn matches_script_query(rel_path: &Path, query: &str) -> bool {
    let normalized = query.trim();
    if rel_path.to_string_lossy() == normalized {
        return true;
    }
    if rel_path.file_name().and_then(|n| n.to_str()) == Some(normalized) {
        return true;
    }
    rel_path.file_stem().and_then(|s| s.to_str()) == Some(normalized)
}

fn resolve_requested_scripts(
    all_entries: &[ScriptEntry],
    queries: &[String],
) -> Result<Vec<PathBuf>> {
    let mut resolved: Vec<PathBuf> = Vec::new();

    for query in queries {
        let matches: Vec<&PathBuf> = all_entries
            .iter()
            .filter(|e| matches_script_query(&e.rel_path, query))
            .map(|e| &e.rel_path)
            .collect();

        match matches.as_slice() {
            [] => {
                let available = all_entries
                    .iter()
                    .map(|e| e.rel_path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                bail!("Script '{query}' not found. Available: {available}");
            }
            [single] => {
                if !resolved.contains(*single) {
                    resolved.push((*single).clone());
                }
            }
            many => {
                let options = many
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                bail!("Script query '{query}' is ambiguous. Use a full path: {options}");
            }
        }
    }

    Ok(resolved)
}

fn merge_installed_scripts(existing: &[PathBuf], added: &[PathBuf]) -> Vec<PathBuf> {
    let mut merged = existing.to_vec();
    for path in added {
        if !merged.contains(path) {
            merged.push(path.clone());
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::script::ScriptCategory;

    fn entry(rel: &str, mandatory: bool) -> ScriptEntry {
        let category = match rel.split('/').next() {
            Some("install") => ScriptCategory::Install,
            Some("apps") => ScriptCategory::Apps,
            _ => ScriptCategory::Setup,
        };

        ScriptEntry {
            name: rel.to_string(),
            rel_path: PathBuf::from(rel),
            category,
            mandatory,
            selected: mandatory,
        }
    }

    #[test]
    fn resolves_script_by_path_filename_or_stem() {
        let entries = vec![
            entry("install/base.sh", true),
            entry("apps/gaming.sh", false),
            entry("setup/docker.sh", false),
        ];

        let res = resolve_requested_scripts(
            &entries,
            &[
                "setup/docker.sh".to_string(),
                "gaming.sh".to_string(),
                "docker".to_string(),
            ],
        )
        .expect("resolving valid script path, filename, and stem must succeed");

        assert_eq!(
            res,
            vec![
                PathBuf::from("setup/docker.sh"),
                PathBuf::from("apps/gaming.sh")
            ]
        );
    }

    #[test]
    fn errors_on_unknown_or_ambiguous_script_query() {
        let entries = vec![entry("apps/foo.sh", false), entry("setup/foo.sh", false)];

        assert!(resolve_requested_scripts(&entries, &["foo".to_string()]).is_err());
        assert!(resolve_requested_scripts(&entries, &["missing".to_string()]).is_err());
        assert_eq!(
            resolve_requested_scripts(&entries, &["setup/foo.sh".to_string()])
                .expect("explicit full script path must resolve unambiguously"),
            vec![PathBuf::from("setup/foo.sh")]
        );
    }

    #[test]
    fn merges_manifest_scripts_without_duplicates() {
        let existing = vec![
            PathBuf::from("install/base.sh"),
            PathBuf::from("apps/cli.sh"),
        ];
        let added = vec![
            PathBuf::from("apps/cli.sh"),
            PathBuf::from("setup/docker.sh"),
        ];

        assert_eq!(
            merge_installed_scripts(&existing, &added),
            vec![
                PathBuf::from("install/base.sh"),
                PathBuf::from("apps/cli.sh"),
                PathBuf::from("setup/docker.sh"),
            ]
        );
    }
}
