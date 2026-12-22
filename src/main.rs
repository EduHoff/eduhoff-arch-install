//! Here is the build point to generate a executable file

use anyhow::Result;
use clap::Parser;

use eduhoff_arch_install::app::{maintain, post_install, tools, wizard};
use eduhoff_arch_install::cli::{Cli, Commands};
use eduhoff_arch_install::ui::theme;

fn main() -> Result<()> {
    let cli = Cli::parse();
    theme::set_dry_run(cli.dry_run);

    match &cli.command {
        None | Some(Commands::Install) => wizard::run_with_cli(&cli),
        Some(Commands::PostInstall(args)) => post_install::run_with_cli(&cli, args),
        Some(Commands::Update(args)) => maintain::run_update(&cli, args),
        Some(Commands::Add(args)) => maintain::run_add(&cli, args),
        Some(Commands::Probe) => tools::run_probe(&cli),
        Some(Commands::Sync { work_dir }) => tools::run_sync(&cli, work_dir.as_deref()),
        Some(Commands::Completions { shell }) => {
            tools::run_completions(*shell);
            Ok(())
        }
        Some(Commands::Man { out_dir }) => tools::run_man(out_dir.as_deref()),
        Some(Commands::InstallAssets { root }) => tools::run_install_assets(&cli, root),
    }
}
