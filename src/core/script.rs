use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScriptCategory {
    Install,
    Apps,
    Setup,
}

impl ScriptCategory {
    #[must_use]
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

pub fn parse_github_tree_sha(
    raw_json: &str,
    folder_name: &str,
) -> Result<Option<String>, serde_json::Error> {
    let parsed: GitTreeResponse = serde_json::from_str(raw_json)?;
    Ok(parsed
        .tree
        .into_iter()
        .find(|e| e.path == folder_name && e.entry_type == "tree")
        .map(|e| e.sha))
}

#[derive(Debug, Deserialize)]
struct GitTreeResponse {
    #[serde(default)]
    tree: Vec<GitTreeEntry>,
}

#[derive(Debug, Deserialize)]
struct GitTreeEntry {
    path: String,
    #[serde(rename = "type")]
    entry_type: String,
    sha: String,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_arch_setup_tree_sha_from_github_response() {
        let sample = r#"{
        "sha": "rootsha",
        "tree": [
            { "path": "Cargo.toml", "type": "blob", "sha": "aaa111" },
            { "path": "arch-setup", "type": "tree", "sha": "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b" }
        ]
    }"#;

        let sha = parse_github_tree_sha(sample, "arch-setup")
            .expect("valid GitHub tree JSON must parse cleanly");
        assert_eq!(
            sha.as_deref(),
            Some("9f86d081884c7d659a2feaa0c55ad015a3bf4f1b")
        );

        let blob_result = parse_github_tree_sha(sample, "Cargo.toml")
            .expect("valid GitHub tree JSON must parse cleanly when filtering out blobs");
        assert!(blob_result.is_none());
    }
}
