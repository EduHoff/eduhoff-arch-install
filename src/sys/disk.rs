use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result};

use crate::core::storage::{DiskAction, DiskPlan, Filesystem, PartitionMode, PartitionRole};
use crate::sys::exe::{create_progress_bar, run_checked};
use crate::ui::theme;

pub fn run_interactive_partitioner(mode: PartitionMode, disk_path: &str) -> Result<()> {
    let tool = match mode {
        PartitionMode::Cfdisk | PartitionMode::EduHoffRecommended | PartitionMode::PortableUsb => {
            "cfdisk"
        }
        PartitionMode::Cgdisk => "cgdisk",
        PartitionMode::Fdisk => "fdisk",
    };

    run_checked(tool, &[disk_path])
}

pub fn release_disk_before_wipe(disk: &str, target_mount: &str) {
    if let Err(err) = Command::new("umount").args(["-R", target_mount]).status() {
        theme::print_warn(&format!(
            "Failed to execute umount -R {target_mount}: {err}"
        ));
    }

    match Command::new("lsblk")
        .args(["-nr", "-o", "PATH,MOUNTPOINT", disk])
        .output()
    {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            for line in stdout.lines().rev() {
                let mut parts = line.split_whitespace();
                let Some(dev_path) = parts.next() else {
                    continue;
                };
                let mount = parts.next().unwrap_or("");
                if mount == "[SWAP]" {
                    run_best_effort("swapoff", &[dev_path]);
                } else if !mount.is_empty() {
                    run_best_effort("umount", &[dev_path]);
                }
            }
        }
        Err(err) => theme::print_warn(&format!(
            "Failed to inspect mounts on {disk} via lsblk: {err}"
        )),
    }

    run_best_effort("udevadm", &["settle"]);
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
    let pb = create_progress_bar(
        ordered.len() as u64,
        if dry_run {
            "Simulating disk plan..."
        } else {
            "Applying disk plan..."
        },
    );

    for action in ordered {
        match action {
            DiskAction::WipeAndCreateGpt { disk } => {
                pb.set_message(format!("Wiping {disk} and creating GPT table"));
                if dry_run {
                    pb.println(theme::format_dry_run(&format!(
                        "umount -R /mnt && wipefs -a {disk} && parted -s {disk} mklabel gpt"
                    )));
                } else {
                    release_disk_before_wipe(disk, "/mnt");
                    run_checked("wipefs", &["-a", disk])?;
                    run_checked("parted", &["-s", disk, "mklabel", "gpt"])?;
                    if let Err(err) = run_checked("udevadm", &["settle"]) {
                        pb.println(format!(
                            "Warning: udevadm settle failed ({err}); continuing."
                        ));
                    }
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
                    pb.println(theme::format_dry_run(&format!(
                        "parted -s {disk} mkpart {name} {start} {end} (role={role:?})"
                    )));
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
                    if let Err(err) = run_checked("partprobe", &[disk]) {
                        pb.println(format!(
                            "Warning: partprobe {disk} failed ({err}); continuing."
                        ));
                    }
                    if let Err(err) = run_checked("udevadm", &["settle"]) {
                        pb.println(format!(
                            "Warning: udevadm settle failed ({err}); continuing."
                        ));
                    }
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
                    pb.println(theme::format_dry_run(&format!(
                        "mount {part_path} /mnt -> create subvolumes {subvolumes:?} -> umount /mnt"
                    )));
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
                    pb.println(theme::format_dry_run(&format!(
                        "mount {part_path} {full_target} ({reason})"
                    )));
                } else {
                    mount_with_opts(part_path, &full_target, None, false, &pb)?;
                }
            }
        }

        pb.inc(1);
    }

    if dry_run {
        pb.finish_with_message(theme::format_dry_run(
            "Disk operations simulated (no changes made).",
        ));
    } else {
        pb.finish_with_message("Disk operations completed.");
    }
    Ok(())
}

fn run_best_effort(program: &str, args: &[&str]) {
    match Command::new(program).args(args).status() {
        Ok(status) if status.success() => {}
        Ok(status) => theme::print_warn(&format!(
            "{program} {} exited with {status} (continuing)",
            args.join(" ")
        )),
        Err(err) => theme::print_warn(&format!(
            "Failed to execute {program} {}: {err} (continuing)",
            args.join(" ")
        )),
    }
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
                pb.println(theme::format_dry_run(&format!(
                    "mkfs.fat -F 32 -n {label} {part_path}"
                )));
            } else {
                run_checked("mkfs.fat", &["-F", "32", "-n", label, part_path])?;
            }
        }
        Filesystem::Btrfs => {
            if dry_run {
                pb.println(theme::format_dry_run(&format!(
                    "mkfs.btrfs -f -L {label} {part_path}"
                )));
            } else {
                run_checked("mkfs.btrfs", &["-f", "-L", label, part_path])?;
            }
        }
        Filesystem::Ext4 => {
            if dry_run {
                pb.println(theme::format_dry_run(&format!(
                    "mkfs.ext4 -F -L {label} {part_path}"
                )));
            } else {
                run_checked("mkfs.ext4", &["-F", "-L", label, part_path])?;
            }
        }
        Filesystem::Ext4NoJournal => {
            if dry_run {
                pb.println(theme::format_dry_run(&format!(
                    "mkfs.ext4 -F -O ^has_journal -L {label} {part_path}"
                )));
            } else {
                run_checked(
                    "mkfs.ext4",
                    &["-F", "-O", "^has_journal", "-L", label, part_path],
                )?;
            }
        }
        Filesystem::F2fs => {
            if dry_run {
                pb.println(theme::format_dry_run(&format!(
                    "mkfs.f2fs -f -l {label} {part_path}"
                )));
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
            Some(opts) => pb.println(theme::format_dry_run(&format!(
                "mount -o {opts} {source} {target}"
            ))),
            None => pb.println(theme::format_dry_run(&format!("mount {source} {target}"))),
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
