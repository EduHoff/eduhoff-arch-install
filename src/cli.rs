//! Centralizes the command-line arguments and subcommands accepted by the program using `clap`.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use clap_complete::Shell;

const SIZES_HELP: &str = "\
SIZES:
  Interactive size prompts (such as swap size and BTRFS root partition size)
  accept plain numbers in MiB or values using [+]<size>{K,M,G,T,P} notation.
  Pressing Enter without typing a value keeps the suggested default.

  Numbers may be followed by binary suffixes: KiB (1024 bytes), MiB (1024^2),
  GiB (1024^3), TiB (1024^4), and PiB (1024^5). Suffixes are case-insensitive
  and the 'iB' part is optional, so 'G', 'g', and 'GiB' all mean the same thing.
  Decimal values such as '1.5G' or '0.5T' are supported, and an optional leading
  '+' (for example '+100G') is accepted for familiarity with fdisk and gdisk.
  Negative values are not allowed.

  If no suffix is given, the value is interpreted as MiB (for example, '8192'
  means 8192 MiB). Values entered in KiB are rounded up to 1 MiB boundaries to
  keep partitions aligned. Zero ('0') is accepted where applicable (such as
  disabling the swapfile); any non-zero size must be at least 1 MiB (1024 KiB).

  Base-10 decimal suffixes (KB, MB, GB, TB, PB) are rejected rather than
  silently converted, to avoid ambiguity with binary units.";

#[derive(Parser, Debug)]
#[command(
    name = "eduhoff-arch-install",
    author,
    version,
    about = "My personal Arch Linux installer and post-install tool.",
    long_about = "My personal Arch Linux installer and post-install tool. It handles disk setup and base system installation from the live ISO, runs post-boot setup scripts on the new system, and helps keep scripts and dotfiles up to date.",
    after_long_help = SIZES_HELP,
    propagate_version = true
)]
pub struct Cli {
    /// Run in simulation mode without modifying disks or executing real scripts
    ///
    /// Prints what would happen instead of formatting partitions, running pacstrap,
    /// changing system files, or executing shell scripts. Safe for testing on a live machine.
    #[arg(short = 'n', long, global = true)]
    pub dry_run: bool,

    /// Use a custom folder for the arch-setup scripts instead of the default location
    ///
    /// By default, the installer looks for scripts bundled in the ISO or in the local repo.
    /// Point this to a local checkout when testing changes to your scripts.
    #[arg(long, value_name = "DIR", global = true)]
    pub scripts_dir: Option<PathBuf>,

    /// Skip GitHub checks and use only local scripts
    ///
    /// Prevents the installer from checking GitHub for newer arch-setup scripts,
    /// using whatever is already present on disk or inside the ISO.
    #[arg(long, global = true)]
    pub offline: bool,

    /// Pre-fill the Git URL for your dotfiles repository
    ///
    /// Sets the default repository URL offered during Phase 1 so you do not have
    /// to type it manually. Cannot be combined with --skip-dotfiles.
    #[arg(long, value_name = "URL", conflicts_with = "skip_dotfiles")]
    pub dotfiles_url: Option<String>,

    /// Skip setting up dotfiles during installation
    ///
    /// Disables dotfiles cloning and removes install/dotfiles.sh from the Phase 2
    /// script queue. Cannot be combined with --dotfiles-url.
    #[arg(long, conflicts_with = "dotfiles_url")]
    pub skip_dotfiles: bool,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Start the interactive Phase 1 installer wizard
    ///
    /// Guides you through hardware checks, user setup, disk partitioning, base installation,
    /// chroot configuration, and Phase 2 staging. This is the default when no subcommand is given.
    #[command(after_long_help = SIZES_HELP)]
    Install,

    /// Run or resume the Phase 2 post-install scripts on the installed system
    ///
    /// Reads the manifest created during Phase 1 and executes the selected install,
    /// apps, and setup scripts after your first boot.
    PostInstall(PostInstallArgs),

    /// Update local arch-setup scripts and dotfiles from GitHub
    ///
    /// Pulls newer arch-setup scripts, updates your local dotfiles repository, or both
    /// on an already installed system.
    Update(UpdateArgs),

    /// Install extra scripts on an already installed system
    ///
    /// Lets you pick and run optional scripts from apps/ and setup/ that were not
    /// installed during Phase 2, either interactively or by passing their names directly.
    Add(AddArgs),

    /// Show detected hardware and disks without making any changes
    ///
    /// Prints firmware mode, CPU, GPU, memory, and available block devices.
    /// Useful for checking what the installer sees before touching any disk.
    Probe,

    /// Check GitHub for newer arch-setup scripts without starting an install
    ///
    /// Compares the local tree SHA against GitHub and downloads the updated scripts
    /// into a working directory if a newer version is available.
    Sync {
        /// Folder where downloaded scripts should be saved
        #[arg(short = 'o', long, value_name = "DIR")]
        work_dir: Option<PathBuf>,
    },

    /// Print a shell autocompletion script to stdout
    #[command(hide = true)]
    Completions {
        /// Shell to generate completions for
        #[arg(value_enum)]
        shell: Shell,
    },

    /// Generate man pages in roff format
    ///
    /// Prints the main man page to stdout by default, or writes pages for the CLI
    /// and all subcommands into the folder given by --out-dir.
    #[command(hide = true)]
    Man {
        /// Folder where generated man pages should be written
        #[arg(short = 'o', long, value_name = "DIR")]
        out_dir: Option<PathBuf>,
    },

    /// Install man pages and shell completions into a target root folder
    #[command(hide = true)]
    InstallAssets {
        /// Target root directory where files will be installed
        #[arg(long, value_name = "DIR", default_value = "/")]
        root: PathBuf,
    },
}

#[derive(Args, Debug, Clone)]
pub struct PostInstallArgs {
    /// Use a specific manifest.json file instead of ~/.eduhoff-postinstall/manifest.json
    #[arg(short = 'm', long, value_name = "FILE")]
    pub manifest: Option<PathBuf>,

    /// Resume the script queue starting at a specific script
    ///
    /// Accepts a relative path or file name such as apps/desktop.sh or desktop.sh,
    /// then runs that script and every remaining script after it.
    #[arg(long, value_name = "SCRIPT", conflicts_with = "only")]
    pub from: Option<String>,

    /// Run only one script from the queue and leave the manifest and login hook untouched
    ///
    /// Accepts a relative path or file name such as apps/desktop.sh or desktop.sh.
    #[arg(long, value_name = "SCRIPT", conflicts_with = "from")]
    pub only: Option<String>,
}

#[derive(Args, Debug, Clone)]
pub struct UpdateArgs {
    /// Update only the local arch-setup scripts from GitHub
    #[arg(long)]
    pub scripts: bool,

    /// Update only the local dotfiles repository and re-apply install/dotfiles.sh
    #[arg(long)]
    pub dotfiles: bool,

    /// Pull dotfiles updates without re-running install/dotfiles.sh
    #[arg(long)]
    pub no_apply: bool,

    /// Use a custom post-install bundle folder instead of ~/.eduhoff-postinstall
    #[arg(long, value_name = "DIR")]
    pub bundle_dir: Option<PathBuf>,

    /// Use a custom local dotfiles folder instead of ~/.dotfiles
    #[arg(long, value_name = "DIR")]
    pub dotfiles_dir: Option<PathBuf>,
}

#[derive(Args, Debug, Clone)]
pub struct AddArgs {
    /// Scripts to run right away, such as setup/docker.sh, gaming.sh, or gaming
    ///
    /// Leave empty to choose scripts from an interactive menu.
    #[arg(value_name = "SCRIPT")]
    pub scripts: Vec<String>,

    /// Sync arch-setup scripts from GitHub before listing or running them
    #[arg(short = 'u', long)]
    pub update: bool,

    /// Also show mandatory install/ scripts in the interactive menu
    #[arg(short = 'a', long)]
    pub all: bool,

    /// Use a custom post-install bundle folder instead of ~/.eduhoff-postinstall
    #[arg(long, value_name = "DIR")]
    pub bundle_dir: Option<PathBuf>,
}
