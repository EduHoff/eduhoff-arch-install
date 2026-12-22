use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, io};

use anyhow::{Context, Result};
use clap::CommandFactory;
use clap_complete::Shell;

use crate::cli::Cli;
use crate::core::config;
use crate::core::hardware::PreflightStatus;
use crate::sys::sync::SyncOutcome;
use crate::sys::{exe, probe, sync};
use crate::ui::theme;

pub fn run_probe(cli: &Cli) -> Result<()> {
    theme::print_banner(cli.dry_run);
    theme::print_section("PROBE", "Hardware & Storage Inventory");

    let hw = probe::probe_hardware()?;
    println!("{hw}\n");

    match hw.evaluate() {
        PreflightStatus::Ok => theme::print_ok("Preflight checks passed."),
        PreflightStatus::Warnings(warnings) => {
            for w in warnings {
                theme::print_warn(&w);
            }
        }
        PreflightStatus::Blocked(blockers) => {
            for b in blockers {
                theme::print_warn(&format!("[BLOCKED] {b}"));
            }
        }
    }

    println!();
    theme::print_info("Block devices (lsblk):");
    match exe::run_output(
        "lsblk",
        &[
            "-o",
            "NAME,PATH,SIZE,TYPE,FSTYPE,LABEL,MOUNTPOINT,MODEL,RM,TRAN",
        ],
    ) {
        Ok(table) => println!("{table}"),
        Err(err) => theme::print_warn(&format!("Could not run lsblk: {err}")),
    }

    Ok(())
}

pub fn run_sync(cli: &Cli, work_dir: Option<&Path>) -> Result<()> {
    theme::print_banner(cli.dry_run);
    theme::print_section("SYNC", "GitHub arch-setup/ Tree SHA Check");

    let source_dir = cli
        .scripts_dir
        .clone()
        .unwrap_or_else(config::default_scripts_dir);
    let target_dir =
        work_dir.map_or_else(|| PathBuf::from("/tmp/eduhoff-arch-setup"), PathBuf::from);

    theme::print_info(&format!("Local source : {}", source_dir.display()));
    theme::print_info(&format!("Target stage : {}", target_dir.display()));

    if cli.offline {
        theme::print_warn("Offline mode (--offline): skipping GitHub check.");
        return Ok(());
    }

    if cli.dry_run {
        theme::print_info("Would check GitHub tree SHA and stage updates if newer.");
        return Ok(());
    }

    match sync::sync_scripts_from_github(&source_dir, &target_dir) {
        SyncOutcome::UpToDate { sha } => {
            let short: String = sha.chars().take(8).collect();
            theme::print_ok(&format!("Local scripts already match GitHub ({short})."));
        }
        SyncOutcome::UpdatedFromGithub { old_sha, new_sha } => {
            let short_new: String = new_sha.chars().take(8).collect();
            let short_old: String = old_sha
                .as_deref()
                .map_or_else(|| "none".to_string(), |s| s.chars().take(8).collect());
            theme::print_ok(&format!(
                "Downloaded updated arch-setup/ ({short_old} -> {short_new}) into {}",
                target_dir.display()
            ));
        }
        SyncOutcome::FallbackLocal { reason } => {
            theme::print_warn(&format!(
                "{reason}. Fallback would use {}",
                source_dir.display()
            ));
        }
    }

    Ok(())
}

pub fn run_completions(shell: Shell) {
    let mut cmd = Cli::command();
    let bin_name = cmd.get_name().to_string();
    clap_complete::generate(shell, &mut cmd, bin_name, &mut io::stdout());
}

pub fn run_man(out_dir: Option<&Path>) -> Result<()> {
    let cmd = Cli::command();

    if let Some(dir) = out_dir {
        if theme::is_dry_run() {
            theme::print_dry_run(&format!("Would generate man pages in {}", dir.display()));
            return Ok(());
        }
        fs::create_dir_all(dir)
            .with_context(|| format!("Failed to create man output directory {}", dir.display()))?;
        clap_mangen::generate_to(cmd, dir)
            .with_context(|| format!("Failed to generate man pages into {}", dir.display()))?;
        theme::print_ok(&format!(
            "Generated man pages (root + subcommands) in {}",
            dir.display()
        ));
    } else {
        clap_mangen::Man::new(cmd)
            .render(&mut io::stdout())
            .context("Failed to render man page to stdout")?;
    }

    Ok(())
}

pub fn install_shell_assets(root: &Path) -> Result<()> {
    let man_dir = root.join("usr/local/share/man/man1");
    fs::create_dir_all(&man_dir)
        .with_context(|| format!("Failed to create {}", man_dir.display()))?;
    clap_mangen::generate_to(Cli::command(), &man_dir)
        .with_context(|| format!("Failed to generate man pages into {}", man_dir.display()))?;

    let bin_name = Cli::command().get_name().to_string();

    let bash_dir = root.join("usr/share/bash-completion/completions");
    fs::create_dir_all(&bash_dir)
        .with_context(|| format!("Failed to create {}", bash_dir.display()))?;
    let mut bash_file = fs::File::create(bash_dir.join(&bin_name))
        .with_context(|| format!("Failed to create bash completion in {}", bash_dir.display()))?;
    let mut cmd_bash = Cli::command();
    clap_complete::generate(
        Shell::Bash,
        &mut cmd_bash,
        bin_name.as_str(),
        &mut bash_file,
    );

    let zsh_dir = root.join("usr/share/zsh/site-functions");
    fs::create_dir_all(&zsh_dir)
        .with_context(|| format!("Failed to create {}", zsh_dir.display()))?;
    let mut zsh_file = fs::File::create(zsh_dir.join(format!("_{bin_name}")))
        .with_context(|| format!("Failed to create zsh completion in {}", zsh_dir.display()))?;
    let mut cmd_zsh = Cli::command();
    clap_complete::generate(Shell::Zsh, &mut cmd_zsh, bin_name.as_str(), &mut zsh_file);

    Ok(())
}

pub fn run_install_assets(cli: &Cli, root: &Path) -> Result<()> {
    if cli.dry_run {
        theme::print_info(&format!(
            "Would install man pages and Bash/Zsh completions under {}",
            root.display()
        ));
        return Ok(());
    }

    install_shell_assets(root)?;

    if root == Path::new("/") {
        match Command::new("mandb").arg("-q").status() {
            Ok(status) if status.success() => {}
            Ok(status) => theme::print_warn(&format!(
                "mandb exited with status {status}; man pages were still installed."
            )),
            Err(err) => theme::print_warn(&format!(
                "Could not refresh mandb ({err}); man pages were still installed."
            )),
        }
    }

    theme::print_ok(&format!(
        "Installed man pages and Bash/Zsh completions under {}",
        root.display()
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_man_pages_and_shell_completions_under_root() {
        let tmp = std::env::temp_dir().join(format!("eduhoff-assets-test-{}", std::process::id()));
        if tmp.exists() {
            fs::remove_dir_all(&tmp).expect("failed to clean stale temporary test directory");
        }

        install_shell_assets(&tmp).expect("install_shell_assets must succeed");

        assert!(
            tmp.join("usr/local/share/man/man1/eduhoff-arch-install.1")
                .is_file()
        );
        assert!(
            tmp.join("usr/local/share/man/man1/eduhoff-arch-install-update.1")
                .is_file()
        );
        assert!(
            tmp.join("usr/share/bash-completion/completions/eduhoff-arch-install")
                .is_file()
        );
        assert!(
            tmp.join("usr/share/zsh/site-functions/_eduhoff-arch-install")
                .is_file()
        );

        fs::remove_dir_all(&tmp).expect("failed to remove temporary test directory");
    }
}
