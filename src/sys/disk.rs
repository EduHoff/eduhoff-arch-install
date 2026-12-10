use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result};

use crate::core::storage::{DiskAction, DiskPlan, Filesystem, PartitionMode, PartitionRole};
use crate::sys::exe::{create_progress_bar, run_checked};

pub fn run_interactive_partitioner(mode: PartitionMode, disk_path: &str) -> Result<()> {
    let tool = match mode {
        PartitionMode::Cfdisk => "cfdisk",
        PartitionMode::Cgdisk => "cgdisk",
        PartitionMode::Fdisk => "fdisk",
        PartitionMode::EduHoffRecommended | PartitionMode::PortableUsb => "cfdisk",
    };

    run_checked(tool, &[disk_path])
}

pub fn release_disk_before_wipe(disk: &str, target_mount: &str) {
    let _ = Command::new("umount").args(["-R", target_mount]).status();

    if let Ok(out) = Command::new("lsblk")
        .args(["-nr", "-o", "PATH,MOUNTPOINT", disk])
        .output()
    {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let lines: Vec<&str> = stdout.lines().collect();
        for line in lines.into_iter().rev() {
            let mut parts = line.split_whitespace();
            let Some(dev_path) = parts.next() else {
                continue;
            };
            let mount = parts.next().unwrap_or("");
            if mount == "[SWAP]" {
                let _ = Command::new("swapoff").arg(dev_path).status();
            } else if !mount.is_empty() {
                let _ = Command::new("umount").arg(dev_path).status();
            }
        }
    }

    let _ = Command::new("udevadm").arg("settle").status();
}

pub fn execute_disk_plan(plan: &DiskPlan, dry_run: bool) -> Result<()> {
    let mut non_mounts = Vec::new();
    let mut mounts = Vec::new();

    for action in &plan.actions {
        match action {
            DiskAction::Mount { .. } | DiskAction::PreserveExisting { .. } => mounts.push(action),
            _ => non_mounts.push(action),
        }
    }

    mounts.sort_by_key(|a| match a {
        DiskAction::Mount { target, .. } => target.len(),
        DiskAction::PreserveExisting { mount_target, .. } => format!("/mnt{mount_target}").len(),
        _ => 0,
    });

    let ordered: Vec<&DiskAction> = non_mounts.into_iter().chain(mounts).collect();
    let pb = create_progress_bar(ordered.len() as u64, "Applying disk plan...");

    for action in ordered {
        match action {
            DiskAction::WipeAndCreateGpt { disk } => {
                pb.set_message(format!("Wiping {disk} and creating GPT table"));
                if dry_run {
                    pb.println(format!("[DRY-RUN] umount -R /mnt && wipefs -a {disk} && parted -s {disk} mklabel gpt"));
                } else {
                    release_disk_before_wipe(disk, "/mnt");
                    run_checked("wipefs", &["-a", disk])?;
                    run_checked("parted", &["-s", disk, "mklabel", "gpt"])?;
                    let _ = run_checked("udevadm", &["settle"]);
                }
            }
            DiskAction::CreatePartition {
                disk,
                part_num,
                name,
                start,
                end,
                role,
            } => {
                pb.set_message(format!("Creating partition {part_num} ({name}) on {disk}"));
                if dry_run {
                    pb.println(format!(
                        "[DRY-RUN] parted -s {disk} mkpart {name} {start} {end} (role={role:?})"
                    ));
                } else {
                    run_checked("parted", &["-s", disk, "mkpart", name, start, end])?;
                    let num_str = part_num.to_string();
                    match role {
                        PartitionRole::Efi => {
                            run_checked("parted", &["-s", disk, "set", &num_str, "esp", "on"])?;
                        }
                        PartitionRole::BiosBoot => {
                            run_checked(
                                "parted",
                                &["-s", disk, "set", &num_str, "bios_grub", "on"],
                            )?;
                        }
                        PartitionRole::Normal => {}
                    }
                    let _ = run_checked("partprobe", &[disk]);
                    let _ = run_checked("udevadm", &["settle"]);
                }
            }

            DiskAction::Format {
                part_path,
                fs,
                label,
            } => {
                pb.set_message(format!("Formatting {part_path} as {}", fs.label()));
                format_partition(part_path, *fs, label, dry_run, &pb)?;
            }

            DiskAction::CreateBtrfsSubvolumes {
                part_path,
                subvolumes,
            } => {
                pb.set_message(format!("Creating BTRFS subvolumes on {part_path}"));
                if dry_run {
                    pb.println(format!(
                        "[DRY-RUN] mount {part_path} /mnt -> create subvolumes {:?} -> umount /mnt",
                        subvolumes
                    ));
                } else {
                    fs::create_dir_all("/mnt")?;
                    run_checked("mount", &[part_path, "/mnt"])?;
                    for subvol in subvolumes {
                        let sub_path = format!("/mnt/{subvol}");
                        run_checked("btrfs", &["subvolume", "create", &sub_path])?;
                    }
                    run_checked("umount", &["/mnt"])?;
                }
            }

            DiskAction::Mount {
                source,
                target,
                options,
            } => {
                pb.set_message(format!("Mounting {source} -> {target}"));
                mount_with_opts(source, target, options.as_deref(), dry_run, &pb)?;
            }

            DiskAction::PreserveExisting {
                part_path,
                mount_target,
                reason,
            } => {
                let full_target = if mount_target.starts_with("/mnt") {
                    mount_target.clone()
                } else {
                    format!("/mnt{mount_target}")
                };
                pb.set_message(format!("Mounting preserved {part_path} -> {full_target}"));
                if dry_run {
                    pb.println(format!(
                        "[DRY-RUN] mount {part_path} {full_target} ({reason})"
                    ));
                } else {
                    mount_with_opts(part_path, &full_target, None, false, &pb)?;
                }
            }
        }

        pb.inc(1);
    }

    pb.finish_with_message("Disk operations completed.");
    Ok(())
}

fn format_partition(
    part_path: &str,
    fs: Filesystem,
    label: &str,
    dry_run: bool,
    pb: &indicatif::ProgressBar,
) -> Result<()> {
    match fs {
        Filesystem::Fat32 => {
            if dry_run {
                pb.println(format!("[DRY-RUN] mkfs.fat -F 32 -n {label} {part_path}"));
            } else {
                run_checked("mkfs.fat", &["-F", "32", "-n", label, part_path])?;
            }
        }
        Filesystem::Btrfs => {
            if dry_run {
                pb.println(format!("[DRY-RUN] mkfs.btrfs -f -L {label} {part_path}"));
            } else {
                run_checked("mkfs.btrfs", &["-f", "-L", label, part_path])?;
            }
        }
        Filesystem::Ext4 => {
            if dry_run {
                pb.println(format!("[DRY-RUN] mkfs.ext4 -F -L {label} {part_path}"));
            } else {
                run_checked("mkfs.ext4", &["-F", "-L", label, part_path])?;
            }
        }
        Filesystem::Ext4NoJournal => {
            if dry_run {
                pb.println(format!(
                    "[DRY-RUN] mkfs.ext4 -F -O ^has_journal -L {label} {part_path}"
                ));
            } else {
                run_checked(
                    "mkfs.ext4",
                    &["-F", "-O", "^has_journal", "-L", label, part_path],
                )?;
            }
        }
        Filesystem::F2fs => {
            if dry_run {
                pb.println(format!("[DRY-RUN] mkfs.f2fs -f -l {label} {part_path}"));
            } else {
                run_checked("mkfs.f2fs", &["-f", "-l", label, part_path])?;
            }
        }
    }
    Ok(())
}

fn mount_with_opts(
    source: &str,
    target: &str,
    options: Option<&str>,
    dry_run: bool,
    pb: &indicatif::ProgressBar,
) -> Result<()> {
    if dry_run {
        match options {
            Some(opts) => pb.println(format!("[DRY-RUN] mount -o {opts} {source} {target}")),
            None => pb.println(format!("[DRY-RUN] mount {source} {target}")),
        }
        return Ok(());
    }

    fs::create_dir_all(Path::new(target))
        .with_context(|| format!("Failed to create mount target {target}"))?;

    match options {
        Some(opts) => run_checked("mount", &["-o", opts, source, target]),
        None => run_checked("mount", &[source, target]),
    }
}
