use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;

use eduhoff_arch_install::app::{maintain, post_install, wizard};
use eduhoff_arch_install::cli::{Cli, Commands};
use eduhoff_arch_install::core::config::default_scripts_dir;
use eduhoff_arch_install::core::hardware::PreflightStatus;
use eduhoff_arch_install::sys::exe::run_output;
use eduhoff_arch_install::sys::probe::probe_hardware;
use eduhoff_arch_install::sys::sync::{SyncOutcome, sync_scripts_from_github};
use eduhoff_arch_install::ui::theme::{
    print_banner, print_info, print_ok, print_section, print_warn,
};

fn main() -> Result<()> {
    let cli = Cli::parse();

    match &cli.command {
        None | Some(Commands::Install) => wizard::run_with_cli(&cli),
        Some(Commands::PostInstall(args)) => post_install::run_with_cli(&cli, args),
        Some(Commands::Update(args)) => maintain::run_update(&cli, args),
        Some(Commands::Add(args)) => maintain::run_add(&cli, args),
        Some(Commands::Probe) => run_probe(&cli),
        Some(Commands::Sync { work_dir }) => run_sync(&cli, work_dir.as_deref()),
    }
}

fn run_probe(cli: &Cli) -> Result<()> {
    print_banner(cli.dry_run);
    print_section("PROBE", "Hardware & Storage Inventory");

    let hw = probe_hardware()?;
    println!("{hw}\n");

    match hw.evaluate() {
        PreflightStatus::Ok => print_ok("Preflight checks passed."),
        PreflightStatus::Warnings(warnings) => {
            for w in warnings {
                print_warn(&w);
            }
        }
        PreflightStatus::Blocked(blockers) => {
            for b in blockers {
                print_warn(&format!("[BLOCKED] {b}"));
            }
        }
    }

    println!();
    print_info("Block devices (lsblk):");
    match run_output(
        "lsblk",
        &[
            "-o",
            "NAME,PATH,SIZE,TYPE,FSTYPE,LABEL,MOUNTPOINT,MODEL,RM,TRAN",
        ],
    ) {
        Ok(table) => println!("{table}"),
        Err(err) => print_warn(&format!("Could not run lsblk: {err}")),
    }

    Ok(())
}

fn run_sync(cli: &Cli, work_dir: Option<&std::path::Path>) -> Result<()> {
    print_banner(cli.dry_run);
    print_section("SYNC", "GitHub arch-setup/ Tree SHA Check");

    let source_dir = cli.scripts_dir.clone().unwrap_or_else(default_scripts_dir);
    let target_dir = work_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp/eduhoff-arch-setup"));

    print_info(&format!("Local source : {}", source_dir.display()));
    print_info(&format!("Target stage : {}", target_dir.display()));

    if cli.offline {
        print_warn("Offline mode (--offline): skipping GitHub check.");
        return Ok(());
    }

    if cli.dry_run {
        print_info("[DRY-RUN] Would check GitHub tree SHA and stage updates if newer.");
        return Ok(());
    }

    match sync_scripts_from_github(&source_dir, &target_dir) {
        SyncOutcome::UpToDate { sha } => {
            let short: String = sha.chars().take(8).collect();
            print_ok(&format!("Local scripts already match GitHub ({short})."));
        }
        SyncOutcome::UpdatedFromGithub { old_sha, new_sha } => {
            let short_new: String = new_sha.chars().take(8).collect();
            let short_old: String = old_sha
                .as_deref()
                .map(|s| s.chars().take(8).collect())
                .unwrap_or_else(|| "none".to_string());
            print_ok(&format!(
                "Downloaded updated arch-setup/ ({short_old} -> {short_new}) into {}",
                target_dir.display()
            ));
        }
        SyncOutcome::FallbackLocal { reason } => {
            print_warn(&format!(
                "{reason}. Fallback would use {}",
                source_dir.display()
            ));
        }
    }

    Ok(())
}
