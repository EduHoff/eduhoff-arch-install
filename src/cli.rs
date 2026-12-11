use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "eduhoff-arch-install",
    author,
    version,
    about = "Interactive Arch Linux installer and post-install orchestrator.",
    long_about = "Personal Arch Linux installer CLI for UEFI/BIOS disk provisioning, base system setup (Phase 1), GitHub script sync, and post-boot automation (Phase 2).",
    propagate_version = true
)]
pub struct Cli {
    /// Simulate destructive operations (disk wipe, pacstrap, chroot, scripts) without executing them
    #[arg(short = 'n', long, global = true)]
    pub dry_run: bool,

    /// Override the directory containing arch-setup scripts (defaults to ISO/local path)
    #[arg(long, value_name = "DIR", global = true)]
    pub scripts_dir: Option<PathBuf>,

    /// Skip GitHub network checks and use local files only
    #[arg(long, global = true)]
    pub offline: bool,

    /// Pre-fill dotfiles Git repository URL
    #[arg(long, value_name = "URL", conflicts_with = "skip_dotfiles")]
    pub dotfiles_url: Option<String>,

    /// Skip dotfiles provisioning by default
    #[arg(long, conflicts_with = "dotfiles_url")]
    pub skip_dotfiles: bool,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Run Phase 1 interactive installer wizard (default when no subcommand is given)
    Install,

    /// Run or resume Phase 2 post-install scripts on the installed system
    PostInstall(PostInstallArgs),

    /// Update local arch-setup scripts and/or dotfiles from GitHub
    Update(UpdateArgs),

    /// Install additional optional scripts after initial setup
    Add(AddArgs),

    /// Print detected firmware (UEFI/BIOS), CPU/GPU, and block devices without modifying anything
    Probe,

    /// Check GitHub for arch-setup/ updates via tree SHA without starting installation
    Sync {
        /// Destination directory to stage synced scripts
        #[arg(short = 'o', long, value_name = "DIR")]
        work_dir: Option<PathBuf>,
    },
}

#[derive(Args, Debug, Clone)]
pub struct PostInstallArgs {
    /// Path to the Phase 2 manifest file generated during Phase 1
    #[arg(short = 'm', long, value_name = "FILE")]
    pub manifest: Option<PathBuf>,

    /// Resume Phase 2 starting from a specific script (e.g. apps/desktop.sh)
    #[arg(long, value_name = "SCRIPT", conflicts_with = "only")]
    pub from: Option<String>,

    /// Run only a single script from the queue (e.g. apps/desktop.sh)
    #[arg(long, value_name = "SCRIPT", conflicts_with = "from")]
    pub only: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct UpdateArgs {
    /// Update only the local arch-setup/ scripts via GitHub tree SHA
    #[arg(long)]
    pub scripts: bool,

    /// Update only ~/.dotfiles (git pull + re-run install/dotfiles.sh)
    #[arg(long)]
    pub dotfiles: bool,

    /// Pull ~/.dotfiles without re-running install/dotfiles.sh
    #[arg(long)]
    pub no_apply: bool,

    /// Override post-install bundle directory (defaults to ~/.eduhoff-postinstall)
    #[arg(long, value_name = "DIR")]
    pub bundle_dir: Option<PathBuf>,

    /// Override local dotfiles repository directory (defaults to ~/.dotfiles)
    #[arg(long, value_name = "DIR")]
    pub dotfiles_dir: Option<PathBuf>,
}

#[derive(Args, Debug, Clone)]
pub struct AddArgs {
    /// Scripts to install (e.g. setup/docker.sh, gaming.sh, gaming). Omit to pick interactively
    #[arg(value_name = "SCRIPT")]
    pub scripts: Vec<String>,

    /// Sync arch-setup/ scripts from GitHub before listing or running
    #[arg(short = 'u', long)]
    pub update: bool,

    /// Include mandatory install/ scripts in the interactive selector
    #[arg(short = 'a', long)]
    pub all: bool,

    /// Override post-install bundle directory (defaults to ~/.eduhoff-postinstall)
    #[arg(long, value_name = "DIR")]
    pub bundle_dir: Option<PathBuf>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn verify_cli_definition() {
        Cli::command().debug_assert();
    }

    #[test]
    fn default_no_args_starts_phase1() {
        let cli = Cli::try_parse_from(["eduhoff-arch-install"]).unwrap();
        assert!(cli.command.is_none());
        assert!(!cli.dry_run);
        assert!(!cli.offline);
    }

    #[test]
    fn parses_post_install_resume_flags() {
        let cli = Cli::try_parse_from([
            "eduhoff-arch-install",
            "post-install",
            "--from",
            "apps/desktop.sh",
            "--dry-run",
        ])
        .unwrap();

        assert!(cli.dry_run);
        match cli.command {
            Some(Commands::PostInstall(args)) => {
                assert_eq!(args.from.as_deref(), Some("apps/desktop.sh"));
                assert!(args.only.is_none());
            }
            other => panic!("expected PostInstall subcommand, got {other:?}"),
        }
    }

    #[test]
    fn rejects_conflicting_from_and_only() {
        let res = Cli::try_parse_from([
            "eduhoff-arch-install",
            "post-install",
            "--from",
            "apps/desktop.sh",
            "--only",
            "apps/cli.sh",
        ]);
        assert!(res.is_err());
    }

    #[test]
    fn parses_update_and_global_offline() {
        let cli = Cli::try_parse_from([
            "eduhoff-arch-install",
            "update",
            "--dotfiles",
            "--no-apply",
            "--offline",
        ])
        .unwrap();

        assert!(cli.offline);
        match cli.command {
            Some(Commands::Update(args)) => {
                assert!(!args.scripts);
                assert!(args.dotfiles);
                assert!(args.no_apply);
            }
            other => panic!("expected Update subcommand, got {other:?}"),
        }
    }

    #[test]
    fn parses_add_with_scripts_and_update_flag() {
        let cli = Cli::try_parse_from([
            "eduhoff-arch-install",
            "add",
            "--update",
            "setup/docker.sh",
            "gaming",
        ])
        .unwrap();

        match cli.command {
            Some(Commands::Add(args)) => {
                assert!(args.update);
                assert_eq!(args.scripts, vec!["setup/docker.sh", "gaming"]);
            }
            other => panic!("expected Add subcommand, got {other:?}"),
        }
    }
}
