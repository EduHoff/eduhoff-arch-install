use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use dialoguer::FuzzySelect;

use crate::sys::exe;
use crate::ui::{prompts, theme};

#[derive(Debug, Clone, Copy, Default)]
pub struct BrowserOptions<'a> {
    pub root_limit: Option<&'a Path>,
    pub show_hidden: bool,
    pub allow_edit_files: bool,
}

enum BrowserEntry {
    SelectCurrent,
    GoParent,
    ToggleHidden,
    ManualPath,
    Cancel,
    Directory(PathBuf),
    File(PathBuf),
}

impl BrowserEntry {
    fn label(&self, show_hidden: bool) -> String {
        match self {
            Self::SelectCurrent => "[Select current directory]".to_string(),
            Self::GoParent => "../".to_string(),
            Self::ToggleHidden => {
                if show_hidden {
                    "[Hide hidden files (.*)]".to_string()
                } else {
                    "[Show hidden files (.*)]".to_string()
                }
            }
            Self::ManualPath => "[Type path manually]".to_string(),
            Self::Cancel => "[Cancel]".to_string(),
            Self::Directory(path) => format!("{}/", entry_name(path)),
            Self::File(path) => entry_name(path),
        }
    }
}

fn entry_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

fn read_dir_entries(dir: &Path, show_hidden: bool) -> Result<(Vec<PathBuf>, Vec<PathBuf>)> {
    let mut dirs = Vec::new();
    let mut files = Vec::new();

    for entry in
        fs::read_dir(dir).with_context(|| format!("Failed to read directory {}", dir.display()))?
    {
        let entry = entry?;
        let name = entry.file_name();
        if !show_hidden && name.to_string_lossy().starts_with('.') {
            continue;
        }

        let path = entry.path();
        if path.is_dir() {
            dirs.push(path);
        } else {
            files.push(path);
        }
    }

    dirs.sort_by_cached_key(|p| entry_name(p).to_lowercase());
    files.sort_by_cached_key(|p| entry_name(p).to_lowercase());

    Ok((dirs, files))
}

fn build_entries(
    current_dir: &Path,
    options: BrowserOptions<'_>,
    show_hidden: bool,
) -> Result<Vec<BrowserEntry>> {
    let can_go_parent = current_dir.parent().is_some()
        && options.root_limit.is_none_or(|limit| current_dir != limit);

    let mut entries = vec![BrowserEntry::SelectCurrent];
    if can_go_parent {
        entries.push(BrowserEntry::GoParent);
    }
    entries.push(BrowserEntry::ToggleHidden);
    if options.root_limit.is_none() {
        entries.push(BrowserEntry::ManualPath);
    }
    entries.push(BrowserEntry::Cancel);

    let (dirs, files) = read_dir_entries(current_dir, show_hidden)?;
    entries.extend(dirs.into_iter().map(BrowserEntry::Directory));
    entries.extend(files.into_iter().map(BrowserEntry::File));

    Ok(entries)
}

pub fn pick_directory(
    prompt: &str,
    start_dir: &Path,
    options: BrowserOptions<'_>,
) -> Result<Option<PathBuf>> {
    let mut current_dir = if start_dir.is_dir() {
        start_dir.to_path_buf()
    } else {
        PathBuf::from("/")
    };
    let mut show_hidden = options.show_hidden;

    loop {
        let entries = build_entries(&current_dir, options, show_hidden)?;
        let labels: Vec<String> = entries.iter().map(|e| e.label(show_hidden)).collect();

        let chosen = FuzzySelect::with_theme(&theme::theme())
            .with_prompt(format!(
                "{prompt} [{}] (type to filter, Esc for vim keys)",
                current_dir.display()
            ))
            .items(&labels)
            .default(0)
            .vim_mode(true)
            .interact()
            .context("Failed to read directory browser selection")?;

        let Some(entry) = entries.into_iter().nth(chosen) else {
            continue;
        };

        match entry {
            BrowserEntry::SelectCurrent => return Ok(Some(current_dir)),
            BrowserEntry::GoParent => {
                if let Some(parent) = current_dir.parent() {
                    current_dir = parent.to_path_buf();
                }
            }
            BrowserEntry::ToggleHidden => show_hidden = !show_hidden,
            BrowserEntry::ManualPath => {
                let typed = prompts::input_non_empty(
                    "Enter directory path",
                    &current_dir.to_string_lossy(),
                )?;
                let candidate = PathBuf::from(typed);
                if candidate.is_dir() {
                    current_dir = candidate;
                } else {
                    theme::print_warn(&format!(
                        "'{}' does not exist or is not a directory.",
                        candidate.display()
                    ));
                }
            }
            BrowserEntry::Cancel => return Ok(None),
            BrowserEntry::Directory(path) => match fs::read_dir(&path) {
                Ok(_) => current_dir = path,
                Err(err) => theme::print_warn(&format!("Cannot open {}: {err}", path.display())),
            },
            BrowserEntry::File(path) => {
                if options.allow_edit_files {
                    if let Err(err) = exe::edit_file_in_editor(&path) {
                        theme::print_warn(&format!("Could not open {}: {err}", path.display()));
                    }
                } else {
                    theme::print_info(&format!(
                        "Read-only preview: {} (select a directory instead)",
                        path.display()
                    ));
                }
            }
        }
    }
}
