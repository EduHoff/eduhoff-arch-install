use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::core::storage::DiskPlan;

#[derive(Debug, Clone)]
pub struct CliOptions {
    pub dry_run: bool,
    pub post_install: bool,
    pub scripts_dir: PathBuf,
    pub manifest_path: Option<PathBuf>,
}

impl CliOptions {
    pub fn from_env() -> Result<Self, String> {
        let mut dry_run = false;
        let mut post_install = false;
        let mut scripts_dir = default_scripts_dir();
        let mut manifest_path = None;

        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--dry-run" => dry_run = true,
                "--post-install" => post_install = true,
                "--scripts-dir" => {
                    let val = args
                        .next()
                        .ok_or_else(|| "--scripts-dir requires a path".to_string())?;
                    scripts_dir = PathBuf::from(val);
                }
                "--manifest" => {
                    let val = args
                        .next()
                        .ok_or_else(|| "--manifest requires a path".to_string())?;
                    manifest_path = Some(PathBuf::from(val));
                }
                "-h" | "--help" => return Err(Self::help_text()),
                other => {
                    return Err(format!(
                        "Unknown argument: {other}\n\n{}",
                        Self::help_text()
                    ));
                }
            }
        }

        Ok(Self {
            dry_run,
            post_install,
            scripts_dir,
            manifest_path,
        })
    }

    pub fn help_text() -> String {
        [
            "Usage: eduhoff-arch-install [OPTIONS]",
            "",
            "Options:",
            "  --dry-run              Simulate the entire flow without modifying disks or running scripts",
            "  --post-install         Run Phase 2 (post-boot) from the saved manifest",
            "  --scripts-dir <DIR>    Directory containing arch-setup (default: ./arch-setup or /usr/local/share/arch-setup)",
            "  --manifest <FILE>      Custom path to the Phase 2 JSON manifest",
            "  -h, --help             Show this help message",
        ]
        .join("\n")
    }
}

fn default_scripts_dir() -> PathBuf {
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
    pub fn from_cli(cli: &CliOptions) -> Self {
        Self {
            dry_run: cli.dry_run,
            portable: false,
            target_mount: PathBuf::from("/mnt"),
            scripts_source_dir: cli.scripts_dir.clone(),
            scripts_work_dir: PathBuf::from("/tmp/eduhoff-arch-setup"),
            user: UserConfig::default(),
            dotfiles: DotfilesSource::default(),
            selected_post_scripts: Vec::new(),
            disk_plan: None,
        }
    }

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
