//! Centralizes the command-line arguments and subcommands accepted by the program using `clap`.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use clap_complete::Shell;

#[derive(Parser, Debug)]
#[command(
    name = "eduhoff-arch-install",
    author,
    version,
    about = "(AI) Interactive Arch Linux installer and post-install orchestrator.",
    long_about = "(AI) Personal Arch Linux installer CLI for UEFI/BIOS disk provisioning, base system setup (Phase 1), GitHub script sync, and post-boot automation (Phase 2).",
    propagate_version = true
)]
pub struct Cli {
    /// (AI) Simulate destructive operations (disk wipe, pacstrap, chroot, scripts) without executing them
    #[arg(short = 'n', long, global = true)]
    pub dry_run: bool,

    /// (AI) Override the directory containing arch-setup scripts (defaults to ISO/local path)
    #[arg(long, value_name = "DIR", global = true)]
    pub scripts_dir: Option<PathBuf>,

    /// (AI) Skip GitHub network checks and use local files only
    #[arg(long, global = true)]
    pub offline: bool,

    /// (AI) Pre-fill dotfiles Git repository URL
    #[arg(long, value_name = "URL", conflicts_with = "skip_dotfiles")]
    pub dotfiles_url: Option<String>,

    /// (AI) Skip dotfiles provisioning by default
    #[arg(long, conflicts_with = "dotfiles_url")]
    pub skip_dotfiles: bool,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// (AI) Run Phase 1 interactive installer wizard (default when no subcommand is given)
    Install,

    /// (AI) Run or resume Phase 2 post-install scripts on the installed system
    PostInstall(PostInstallArgs),

    /// (AI) Update local arch-setup scripts and/or dotfiles from GitHub
    Update(UpdateArgs),

    /// (I'll try to make better it this one) Install optional scripts after the initial setup.
    ///
    /// Displays available scripts from the local bundle (or updates them from `GitHub` with
    /// `--update`), filtering out those already installed. Useful for adding extra tools later.
    Add(AddArgs),

    /// (AI) Print detected firmware (UEFI/BIOS), CPU/GPU, and block devices without modifying anything
    Probe,

    /// (AI) Check GitHub for arch-setup/ updates via tree SHA without starting installation
    Sync {
        /// (AI) Destination directory to stage synced scripts
        #[arg(short = 'o', long, value_name = "DIR")]
        work_dir: Option<PathBuf>,
    },

    /// (AI) Generate shell completion scripts
    #[command(hide = true)]
    Completions {
        /// (AI) Target shell
        #[arg(value_enum)]
        shell: Shell,
    },

    /// (AI) Generate man page(s) in roff format (prints main page to stdout if --out-dir is omitted)
    #[command(hide = true)]
    Man {
        /// (AI) Directory to write man pages for the CLI and all subcommands
        #[arg(short = 'o', long, value_name = "DIR")]
        out_dir: Option<PathBuf>,
    },

    /// (AI) Install man pages and Bash/Zsh completions under a target root directory
    #[command(hide = true)]
    InstallAssets {
        /// (AI) Target root directory (defaults to / for the current system)
        #[arg(long, value_name = "DIR", default_value = "/")]
        root: PathBuf,
    },
}

#[derive(Args, Debug, Clone)]
pub struct PostInstallArgs {
    /// (AI) Path to the Phase 2 manifest file generated during Phase 1
    #[arg(short = 'm', long, value_name = "FILE")]
    pub manifest: Option<PathBuf>,

    /// (AI) Resume Phase 2 starting from a specific script (e.g. apps/desktop.sh)
    #[arg(long, value_name = "SCRIPT", conflicts_with = "only")]
    pub from: Option<String>,

    /// (AI) Run only a single script from the queue (e.g. apps/desktop.sh)
    #[arg(long, value_name = "SCRIPT", conflicts_with = "from")]
    pub only: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct UpdateArgs {
    /// (AI) Update only the local arch-setup/ scripts via GitHub tree SHA
    #[arg(long)]
    pub scripts: bool,

    /// (AI) Update only ~/.dotfiles (git pull + re-run install/dotfiles.sh)
    #[arg(long)]
    pub dotfiles: bool,

    /// (AI) Pull ~/.dotfiles without re-running install/dotfiles.sh
    #[arg(long)]
    pub no_apply: bool,

    /// (AI) Override post-install bundle directory (defaults to ~/.eduhoff-postinstall)
    #[arg(long, value_name = "DIR")]
    pub bundle_dir: Option<PathBuf>,

    /// (AI) Override local dotfiles repository directory (defaults to ~/.dotfiles)
    #[arg(long, value_name = "DIR")]
    pub dotfiles_dir: Option<PathBuf>,
}

#[derive(Args, Debug, Clone)]
pub struct AddArgs {
    /// (AI) cripts to install (e.g. setup/docker.sh, gaming.sh, gaming). Omit to pick interactively
    #[arg(value_name = "SCRIPT")]
    pub scripts: Vec<String>,

    /// (AI) Sync arch-setup/ scripts from GitHub before listing or running
    #[arg(short = 'u', long)]
    pub update: bool,

    /// (AI) Include mandatory install/ scripts in the interactive selector
    #[arg(short = 'a', long)]
    pub all: bool,

    /// (AI) Override post-install bundle directory (defaults to ~/.eduhoff-postinstall)
    #[arg(long, value_name = "DIR")]
    pub bundle_dir: Option<PathBuf>,
}

#[allow(clippy::panic, reason = "panic is allowed in test modules")]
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
        let cli = Cli::try_parse_from(["eduhoff-arch-install"])
            .expect("default invocation without subcommand must parse successfully");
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
        .expect("post-install with --from and --dry-run must parse successfully");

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
        .expect("update subcommand with --dotfiles, --no-apply, and --offline must parse");

        assert!(cli.offline);
        match cli.command {
            Some(Commands::Update(args)) => {
                assert!(!args.scripts);
                assert!(args.dotfiles);
                assert!(args.no_apply);
            }
            other => panic!("expected update subcommand, got {other:?}"),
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
        .expect("add subcommand with --update and script arguments must parse");

        match cli.command {
            Some(Commands::Add(args)) => {
                assert!(args.update);
                assert_eq!(args.scripts, vec!["setup/docker.sh", "gaming"]);
            }
            other => panic!("expected add subcommand, got {other:?}"),
        }
    }

    #[test]
    fn parses_completions_subcommand() {
        let cli = Cli::try_parse_from(["eduhoff-arch-install", "completions", "bash"])
            .expect("completions subcommand with bash shell must parse");

        match cli.command {
            Some(Commands::Completions { shell }) => assert_eq!(shell, Shell::Bash),
            other => panic!("expected Completions subcommand, got {other:?}"),
        }
    }

    #[test]
    fn parses_install_assets_with_default_root() {
        let cli = Cli::try_parse_from(["eduhoff-arch-install", "install-assets"])
            .expect("install-assets without --root must default to /");

        match cli.command {
            Some(Commands::InstallAssets { root }) => assert_eq!(root, PathBuf::from("/")),
            other => panic!("expected InstallAssets subcommand, got {other:?}"),
        }
    }
}
