use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScriptCategory {
    Install,
    Apps,
    Setup,
}

impl ScriptCategory {
    pub fn folder(self) -> &'static str {
        match self {
            Self::Install => "install",
            Self::Apps => "apps",
            Self::Setup => "setup",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScriptEntry {
    pub name: String,
    pub category: ScriptCategory,
    pub rel_path: PathBuf,
    pub mandatory: bool,
    pub selected: bool,
}

pub fn discover_post_install_scripts(arch_setup_dir: &Path) -> Result<Vec<ScriptEntry>> {
    let mut entries = Vec::new();

    for category in [
        ScriptCategory::Install,
        ScriptCategory::Apps,
        ScriptCategory::Setup,
    ] {
        let dir = arch_setup_dir.join(category.folder());
        if !dir.is_dir() {
            continue;
        }

        let mut files: Vec<PathBuf> = fs::read_dir(&dir)
            .with_context(|| format!("Failed to read directory {}", dir.display()))?
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("sh"))
            .collect();
        files.sort();

        for path in files {
            let Some(file_name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };

            if category == ScriptCategory::Install
                && matches!(file_name, "pacstrap.sh" | "chroot.sh")
            {
                continue;
            }

            let mandatory = category == ScriptCategory::Install
                && matches!(file_name, "base.sh" | "dotfiles.sh");

            let rel_path = PathBuf::from(category.folder()).join(file_name);
            let name = format!("{}/{}", category.folder(), file_name);

            entries.push(ScriptEntry {
                name,
                category,
                rel_path,
                mandatory,
                selected: mandatory,
            });
        }
    }

    Ok(entries)
}
