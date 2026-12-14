use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::{fs, io::ErrorKind};

use anyhow::{Context, Result, bail};

use crate::core::script::parse_github_tree_sha;
use crate::ui::theme::print_warn;

pub const DEFAULT_REPO_OWNER: &str = "EduHoff";
pub const DEFAULT_REPO_NAME: &str = "eduhoff-arch-install";
pub const DEFAULT_BRANCH: &str = "main";
pub const DEFAULT_SUBDIR: &str = "arch-setup";
pub const TREE_SHA_FILE: &str = ".arch-setup-tree-sha";

const REQUIRED_SCRIPTS: &[&str] = &[
    "install/pacstrap.sh",
    "install/chroot.sh",
    "install/base.sh",
    "install/dotfiles.sh",
];

#[derive(Debug, Clone)]
pub enum SyncOutcome {
    UpToDate {
        sha: String,
    },
    UpdatedFromGithub {
        old_sha: Option<String>,
        new_sha: String,
    },
    FallbackLocal {
        reason: String,
    },
}

#[must_use]
pub fn sync_scripts_from_github(source_dir: &Path, work_dir: &Path) -> SyncOutcome {
    let local_sha = read_local_sha(source_dir);

    let remote_sha = match fetch_remote_tree_sha(
        DEFAULT_REPO_OWNER,
        DEFAULT_REPO_NAME,
        DEFAULT_BRANCH,
        DEFAULT_SUBDIR,
    ) {
        Ok(sha) => sha,
        Err(err) => {
            return SyncOutcome::FallbackLocal {
                reason: format!("GitHub check failed ({err:#})"),
            };
        }
    };

    if local_sha.as_deref() == Some(remote_sha.as_str()) {
        return SyncOutcome::UpToDate { sha: remote_sha };
    }

    match download_and_stage_subdir(
        DEFAULT_REPO_OWNER,
        DEFAULT_REPO_NAME,
        DEFAULT_BRANCH,
        DEFAULT_SUBDIR,
        &remote_sha,
        work_dir,
    ) {
        Ok(()) => SyncOutcome::UpdatedFromGithub {
            old_sha: local_sha,
            new_sha: remote_sha,
        },
        Err(err) => SyncOutcome::FallbackLocal {
            reason: format!("Failed to fetch updated scripts ({err:#})"),
        },
    }
}

fn read_local_sha(source_dir: &Path) -> Option<String> {
    fs::read_to_string(source_dir.join(TREE_SHA_FILE))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn fetch_remote_tree_sha(owner: &str, repo: &str, branch: &str, subdir: &str) -> Result<String> {
    let url = format!("https://api.github.com/repos/{owner}/{repo}/git/trees/{branch}");
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--tlsv1.2",
            "--connect-timeout",
            "5",
            "--max-time",
            "10",
            "-H",
            "User-Agent: eduhoff-arch-install",
            "-H",
            "Accept: application/vnd.github+json",
            &url,
        ])
        .output()
        .context("Failed to execute curl")?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        bail!("curl exited with {}: {}", out.status, stderr.trim());
    }

    let body = String::from_utf8(out.stdout).context("Invalid UTF-8 in GitHub API response")?;
    parse_github_tree_sha(&body, subdir)
        .context("Failed to parse GitHub tree JSON")?
        .with_context(|| format!("Folder '{subdir}' not found in {owner}/{repo}@{branch}"))
}

fn download_and_stage_subdir(
    owner: &str,
    repo: &str,
    branch: &str,
    subdir: &str,
    remote_sha: &str,
    work_dir: &Path,
) -> Result<()> {
    let parent = match work_dir.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    fs::create_dir_all(parent)
        .with_context(|| format!("Failed to create parent directory {}", parent.display()))?;

    let tmp_root = parent.join(format!(".eduhoff-sync-tmp-{}", std::process::id()));
    if let Err(err) = fs::remove_dir_all(&tmp_root)
        && err.kind() != ErrorKind::NotFound
    {
        return Err(err).with_context(|| {
            format!(
                "Failed to clean stale temporary directory {}",
                tmp_root.display()
            )
        });
    }
    fs::create_dir_all(&tmp_root)?;

    let backup = tmp_root.join("previous");

    let result = (|| -> Result<()> {
        let tarball = tmp_root.join("repo.tar.gz");
        let extracted = tmp_root.join("arch-setup");
        fs::create_dir_all(&extracted)?;

        let url = format!("https://codeload.github.com/{owner}/{repo}/tar.gz/refs/heads/{branch}");
        let dl = Command::new("curl")
            .args([
                "-fsSL",
                "--proto",
                "=https",
                "--tlsv1.2",
                "--connect-timeout",
                "10",
                "--max-time",
                "45",
                "-H",
                "User-Agent: eduhoff-arch-install",
                "-o",
                tarball.to_str().context("Non-UTF8 tarball path")?,
                &url,
            ])
            .status()
            .context("Failed to execute curl for tarball")?;

        if !dl.success() {
            bail!("Tarball download failed with {dl}");
        }

        let pattern = format!("*/{subdir}/*");
        let unpack = Command::new("tar")
            .args([
                "-xzf",
                tarball.to_str().context("Non-UTF8 tarball path")?,
                "--no-same-owner",
                "--strip-components=2",
                "--wildcards",
                "-C",
                extracted.to_str().context("Non-UTF8 extract path")?,
                &pattern,
            ])
            .status()
            .context("Failed to execute tar")?;

        if !unpack.success() {
            bail!("tar extraction failed with {unpack}");
        }

        validate_scripts_tree(&extracted)?;
        ensure_sh_executable(&extracted)?;
        fs::write(extracted.join(TREE_SHA_FILE), format!("{remote_sha}\n"))?;

        let had_existing = work_dir.exists();
        if had_existing {
            fs::rename(work_dir, &backup).with_context(|| {
                format!(
                    "Failed to move existing {} to temporary backup",
                    work_dir.display()
                )
            })?;
        }

        if let Err(err) = fs::rename(&extracted, work_dir) {
            if had_existing && let Err(rollback_err) = fs::rename(&backup, work_dir) {
                bail!(
                    "Failed to stage synced scripts into {} ({err}), and failed to restore backup from {} ({rollback_err})",
                    work_dir.display(),
                    backup.display()
                );
            }
            return Err(err).with_context(|| {
                format!("Failed to stage synced scripts into {}", work_dir.display())
            });
        }

        Ok(())
    })();

    if (result.is_ok() || !backup.exists())
        && let Err(err) = fs::remove_dir_all(&tmp_root)
        && err.kind() != ErrorKind::NotFound
    {
        print_warn(&format!(
            "Failed to remove temporary sync directory {}: {err}",
            tmp_root.display()
        ));
    }

    result
}

fn validate_scripts_tree(dir: &Path) -> Result<()> {
    for rel in REQUIRED_SCRIPTS {
        if !dir.join(rel).is_file() {
            bail!("Downloaded arch-setup is missing required script: {rel}");
        }
    }
    Ok(())
}

fn ensure_sh_executable(dir: &Path) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            ensure_sh_executable(&path)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("sh") {
            let mut perms = fs::metadata(&path)?.permissions();
            perms.set_mode(perms.mode() | 0o755);
            fs::set_permissions(&path, perms)?;
        }
    }
    Ok(())
}
