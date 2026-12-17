//! This part runs the terminal in pratice

use std::env;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use indicatif::{ProgressBar, ProgressStyle};

use crate::ui::theme::print_warn;

pub fn run_checked(program: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(program)
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .with_context(|| format!("Failed to spawn '{program}'"))?;

    if !status.success() {
        bail!(
            "Command '{program} {}' exited with status {status}",
            args.join(" ")
        );
    }
    Ok(())
}

pub fn run_output(program: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .with_context(|| format!("Failed to spawn '{program}'"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!(
            "Command '{program} {}' failed ({}): {}",
            args.join(" "),
            output.status,
            stderr.trim()
        );
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[must_use]
pub fn command_exists(program: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {program} >/dev/null 2>&1")])
        .status()
        .is_ok_and(|s| s.success())
}

pub fn open_manual_shell(working_dir: Option<&Path>) -> Result<()> {
    println!("\n==> Entering manual shell. Type 'exit' to return to the guided installer.\n");

    let mut cmd = Command::new("bash");
    if let Some(dir) = working_dir
        && dir.is_dir()
    {
        cmd.current_dir(dir);
    }

    let status = cmd
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .context("Failed to start interactive bash shell")?;

    if !status.success() {
        print_warn(&format!(
            "Manual shell exited with {status}; returning to guided installer."
        ));
    }

    println!("\n==> Returned to guided installer.\n");
    Ok(())
}

pub fn pick_directory_with_yazi(start_dir: &Path) -> Result<Option<PathBuf>> {
    if !command_exists("yazi") {
        bail!("'yazi' is not installed or not in PATH");
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let cwd_file = env::temp_dir().join(format!("eduhoff-yazi-cwd-{stamp}"));

    let target = if start_dir.is_dir() {
        start_dir
    } else {
        Path::new("/")
    };

    let status = Command::new("yazi")
        .arg("--cwd-file")
        .arg(&cwd_file)
        .arg(target)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .context("Failed to run yazi")?;

    let chosen = if status.success() && cwd_file.is_file() {
        let raw = fs::read_to_string(&cwd_file).unwrap_or_default();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(PathBuf::from(trimmed))
        }
    } else {
        None
    };

    if let Err(err) = fs::remove_file(&cwd_file)
        && err.kind() != ErrorKind::NotFound
    {
        print_warn(&format!(
            "Failed to remove temporary yazi cwd file {}: {err}",
            cwd_file.display()
        ));
    }

    Ok(chosen)
}

pub fn edit_file_in_editor(file_path: &Path) -> Result<()> {
    let editor = env::var("EDITOR")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| {
            ["nvim", "vim", "nano", "vi"]
                .into_iter()
                .find(|bin| command_exists(bin))
                .map(ToString::to_string)
        })
        .unwrap_or_else(|| "vi".to_string());

    run_checked(&editor, &[&file_path.to_string_lossy()])
}

pub fn copy_dir_all(src: &Path, dst: &Path) -> Result<()> {
    if dst.exists() {
        fs::remove_dir_all(dst)
            .with_context(|| format!("Failed to clean destination {}", dst.display()))?;
    }
    fs::create_dir_all(dst)
        .with_context(|| format!("Failed to create directory {}", dst.display()))?;

    for entry in fs::read_dir(src)
        .with_context(|| format!("Failed to read source directory {}", src.display()))?
    {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target_path = dst.join(entry.file_name());

        if file_type.is_dir() {
            copy_dir_all(&entry.path(), &target_path)?;
        } else {
            fs::copy(entry.path(), &target_path).with_context(|| {
                format!(
                    "Failed to copy {} to {}",
                    entry.path().display(),
                    target_path.display()
                )
            })?;
        }
    }

    Ok(())
}

#[must_use]
pub fn create_spinner(message: &str) -> ProgressBar {
    let pb = ProgressBar::new_spinner();
    let style = ProgressStyle::with_template("{spinner:.cyan} {msg}")
        .unwrap_or_else(|_| ProgressStyle::default_spinner())
        .tick_strings(&["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏", "✓"]);
    pb.set_style(style);
    pb.set_message(message.to_string());
    pb.enable_steady_tick(Duration::from_millis(80));
    pb
}

#[must_use]
pub fn create_progress_bar(len: u64, message: &str) -> ProgressBar {
    let pb = ProgressBar::new(len);
    let style = ProgressStyle::with_template(
        "{spinner:.green} [{elapsed_precise}] [{bar:32.cyan/blue}] {pos}/{len} {msg}",
    )
    .unwrap_or_else(|_| ProgressStyle::default_bar())
    .progress_chars("=>-");
    pb.set_style(style);
    pb.set_message(message.to_string());
    pb
}
