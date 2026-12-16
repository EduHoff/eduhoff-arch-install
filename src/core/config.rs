//! here is where located the configuration option for the whole program

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::cli::Cli;
use crate::core::storage::DiskPlan;

#[must_use]
pub fn default_scripts_dir() -> PathBuf {
    let local = PathBuf::from("./arch-setup");
    if local.is_dir() {
        return local;
    }
    PathBuf::from("/usr/local/share/arch-setup")
}

#[derive(Debug, Clone)]
pub struct UserConfig {
    pub username: String,
    pub hostname: String,
    pub keymap: String,
    pub timezone: String,
    pub locale: String,
    pub user_password: String,
    pub root_password: String,
    pub same_root_password: bool,
    pub swap_mib: u64,
    pub hibernation: bool,
    pub existing_home_part: Option<String>,
    pub existing_home_selected_dir: Option<PathBuf>,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            username: "eduhoff".to_string(),
            hostname: "eduhoff-arch".to_string(),
            keymap: "br-abnt2".to_string(),
            timezone: "America/Sao_Paulo".to_string(),
            locale: "en_US.UTF-8".to_string(),
            user_password: String::new(),
            root_password: String::new(),
            same_root_password: true,
            swap_mib: 0,
            hibernation: false,
            existing_home_part: None,
            existing_home_selected_dir: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DotfilesSource {
    GitHub(String),
    LocalPath(PathBuf),
    Skip,
}

impl Default for DotfilesSource {
    fn default() -> Self {
        Self::GitHub("https://github.com/EduHoff/eduhoff-dotfiles.git".to_string())
    }
}

#[derive(Debug, Clone)]
pub struct InstallConfig {
    pub dry_run: bool,
    pub offline: bool,
    pub portable: bool,
    pub target_mount: PathBuf,
    pub scripts_source_dir: PathBuf,
    pub scripts_work_dir: PathBuf,
    pub user: UserConfig,
    pub dotfiles: DotfilesSource,
    pub selected_post_scripts: Vec<PathBuf>,
    pub disk_plan: Option<DiskPlan>,
}

impl InstallConfig {
    pub fn from_cli(cli: &Cli) -> Self {
        let dotfiles = if cli.skip_dotfiles {
            DotfilesSource::Skip
        } else if let Some(url) = &cli.dotfiles_url {
            DotfilesSource::GitHub(url.clone())
        } else {
            DotfilesSource::default()
        };

        Self {
            dry_run: cli.dry_run,
            offline: cli.offline,
            portable: false,
            target_mount: PathBuf::from("/mnt"),
            scripts_source_dir: cli.scripts_dir.clone().unwrap_or_else(default_scripts_dir),
            scripts_work_dir: PathBuf::from("/tmp/eduhoff-arch-setup"),
            user: UserConfig::default(),
            dotfiles,
            selected_post_scripts: Vec::new(),
            disk_plan: None,
        }
    }

    #[must_use]
    pub fn to_post_install_manifest(&self) -> PostInstallManifest {
        PostInstallManifest {
            username: self.user.username.clone(),
            dotfiles: self.dotfiles.clone(),
            scripts: self.selected_post_scripts.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostInstallManifest {
    pub username: String,
    pub dotfiles: DotfilesSource,
    pub scripts: Vec<PathBuf>,
}
