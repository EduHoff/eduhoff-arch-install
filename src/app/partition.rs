use anyhow::{Context, Result};

use crate::app::wizard::StepNav;
use crate::core::config::InstallConfig;
use crate::core::storage::{
    BlockDevice, DEFAULT_EFI_SIZE_MIB, DiskPlan, EfiStrategy, Filesystem, PartitionMode,
    find_efi_partitions, plan_eduhoff_dual_disk, plan_eduhoff_single_disk, plan_portable_usb,
};
use crate::sys::disk::{execute_disk_plan, release_disk_before_wipe, run_interactive_partitioner};
use crate::sys::exe::open_manual_shell;
use crate::sys::probe::list_block_devices;
use crate::ui::prompts::{
    MenuOutcome, confirm, confirm_typed_phrase, input_u64, select_menu, select_simple,
};
use crate::ui::summary::{
    format_disk_label, format_partition_label, print_disk_inventory, print_disk_plan_simulation,
};
use crate::ui::theme::{print_info, print_ok, print_section, print_warn};

pub fn run(cfg: &mut InstallConfig, is_uefi: bool) -> Result<StepNav> {
    print_section("4 / 6", "Disk Partitioning & Formatting");

    loop {
        if let Some(existing_plan) = cfg.disk_plan.clone() {
            print_info(&format!(
                "Disk layout is already applied and mounted on /mnt (root: {}).",
                existing_plan.root_part
            ));
            let keep_choices = vec![
                "Keep current layout mounted at /mnt and continue to Step 5".to_string(),
                "Unmount /mnt and re-partition from scratch".to_string(),
            ];
            match select_menu(
                "Disk already configured. What do you want to do?",
                &keep_choices,
                0,
                true,
            )? {
                MenuOutcome::Selected(0) => return Ok(StepNav::Next),
                MenuOutcome::Selected(1) => {
                    if !cfg.dry_run {
                        for disk in &existing_plan.target_disks_to_wipe {
                            release_disk_before_wipe(disk, "/mnt");
                        }
                    }
                    cfg.disk_plan = None;
                    print_ok("Unmounted /mnt. You can now choose a new disk layout.");
                }
                MenuOutcome::Back => return Ok(StepNav::Back),
                MenuOutcome::ManualShell => {
                    open_manual_shell(None)?;
                    continue;
                }
                MenuOutcome::Selected(_) => continue,
            }
        }

        let devices = list_block_devices()?;
        let disks: Vec<BlockDevice> = devices.iter().filter(|d| d.is_disk()).cloned().collect();

        if disks.is_empty() {
            print_warn("No block disks detected. Opening manual shell or retrying...");
            open_manual_shell(None)?;
            continue;
        }

        print_disk_inventory(&devices);

        let mode_items = vec![
            "EduHoff Recommended (BTRFS root with subvolumes + EXT4 /home)".to_string(),
            "Portable USB Arch (flash-optimized: no journal / F2FS + --removable GRUB)".to_string(),
            "cfdisk (visual ncurses partitioner - MBR/GPT)".to_string(),
            "cgdisk (visual ncurses partitioner - GPT focused)".to_string(),
            "fdisk (classic CLI partitioner)".to_string(),
        ];

        match select_menu("Choose partitioning strategy:", &mode_items, 0, true)? {
            MenuOutcome::Back => return Ok(StepNav::Back),
            MenuOutcome::ManualShell => open_manual_shell(None)?,
            MenuOutcome::Selected(0) => {
                if let Some(plan) = build_eduhoff_plan(cfg, &devices, &disks, is_uefi)?
                    && review_and_apply_plan(cfg, plan)?
                {
                    return Ok(StepNav::Next);
                }
            }
            MenuOutcome::Selected(1) => {
                if let Some(plan) = build_portable_plan(&disks, is_uefi)?
                    && review_and_apply_plan(cfg, plan)?
                {
                    return Ok(StepNav::Next);
                }
            }
            MenuOutcome::Selected(idx @ 2..=4) => {
                let mode = match idx {
                    2 => PartitionMode::Cfdisk,
                    3 => PartitionMode::Cgdisk,
                    _ => PartitionMode::Fdisk,
                };
                if run_manual_tool_flow(cfg, mode, &disks, is_uefi)? {
                    return Ok(StepNav::Next);
                }
            }
            MenuOutcome::Selected(_) => {}
        }
    }
}

fn build_eduhoff_plan(
    cfg: &InstallConfig,
    all_devices: &[BlockDevice],
    disks: &[BlockDevice],
    is_uefi: bool,
) -> Result<Option<DiskPlan>> {
    let layout_choices = if disks.len() >= 2 {
        vec![
            "Dual-disk layout (SSD 1: BTRFS system | SSD 2: EXT4 /home)".to_string(),
            "Single-disk layout (all partitions on one SSD/laptop)".to_string(),
        ]
    } else {
        vec!["Single-disk layout (all partitions on one SSD/laptop)".to_string()]
    };

    let layout_idx = match select_menu("Select EduHoff disk layout:", &layout_choices, 0, true)? {
        MenuOutcome::Selected(i) => i,
        MenuOutcome::ManualShell => {
            open_manual_shell(None)?;
            return Ok(None);
        }
        MenuOutcome::Back => return Ok(None),
    };

    let is_dual = disks.len() >= 2 && layout_idx == 0;
    let disk_labels: Vec<String> = disks.iter().map(format_disk_label).collect();

    if is_dual {
        let sys_idx = select_simple(
            "Select SYSTEM disk (will be wiped for BTRFS):",
            &disk_labels,
            0,
        )?;
        let sys_disk = disks
            .get(sys_idx)
            .context("Selected system disk index out of bounds")?;

        let home_candidates: Vec<&BlockDevice> =
            disks.iter().filter(|d| d.path != sys_disk.path).collect();
        let home_labels: Vec<String> = home_candidates
            .iter()
            .copied()
            .map(format_disk_label)
            .collect();
        let home_idx = select_simple("Select /HOME disk (EXT4):", &home_labels, 0)?;
        let home_disk = home_candidates
            .get(home_idx)
            .copied()
            .context("Selected /home disk index out of bounds")?;

        let (format_home, preserved_home_part) =
            if let Some(existing) = &cfg.user.existing_home_part {
                print_ok(&format!(
                    "Preserving previously selected /home partition: {existing}"
                ));
                (false, Some(existing.as_str()))
            } else {
                let wipe_home = confirm(
                    &format!(
                        "Format {} as fresh EXT4 for /home? (Choose No to preserve existing data)",
                        home_disk.path
                    ),
                    false,
                )?;
                (wipe_home, None)
            };

        let efi = if is_uefi {
            Some(choose_efi_strategy(all_devices, sys_disk)?)
        } else {
            None
        };
        Ok(Some(plan_eduhoff_dual_disk(
            sys_disk,
            home_disk,
            efi,
            format_home,
            preserved_home_part,
        )))
    } else {
        let sys_idx = select_simple("Select target disk:", &disk_labels, 0)?;
        let disk = disks
            .get(sys_idx)
            .context("Selected target disk index out of bounds")?;
        let efi = if is_uefi {
            Some(choose_efi_strategy(all_devices, disk)?)
        } else {
            None
        };

        let root_size_mib = if cfg.user.existing_home_part.is_some() {
            0
        } else {
            let total_mib = disk.size_mib();
            let reserved_boot_mib = if is_uefi { DEFAULT_EFI_SIZE_MIB + 1 } else { 3 };
            let max_root_mib = total_mib.saturating_sub(reserved_boot_mib + 1024);
            let default_root_mib = if total_mib >= 96 * 1024 {
                (total_mib / 3).min(120 * 1024)
            } else {
                (total_mib / 2).min(max_root_mib).max(1024)
            };

            loop {
                let chosen = input_u64(
                    &format!(
                        "Root (BTRFS) partition size in MiB (disk total: {total_mib} MiB; max: {max_root_mib} MiB; remainder -> EXT4 /home)"
                    ),
                    default_root_mib,
                )?;
                if (1024..=max_root_mib).contains(&chosen) {
                    break chosen;
                }
                print_warn(&format!(
                    "Enter a value between 1024 and {max_root_mib} MiB so /home still has space."
                ));
            }
        };

        Ok(Some(plan_eduhoff_single_disk(
            disk,
            root_size_mib,
            efi,
            cfg.user.existing_home_part.as_deref(),
        )))
    }
}

fn choose_efi_strategy(
    all_devices: &[BlockDevice],
    wiped_disk: &BlockDevice,
) -> Result<EfiStrategy> {
    let reusable_efis: Vec<&BlockDevice> = find_efi_partitions(all_devices)
        .into_iter()
        .filter(|p| !p.path.starts_with(&wiped_disk.path))
        .collect();

    if !reusable_efis.is_empty() {
        let mut choices = vec![format!(
            "Create a new FAT32 EFI partition ({DEFAULT_EFI_SIZE_MIB} MiB) on {}",
            wiped_disk.path
        )];
        for efi in &reusable_efis {
            choices.push(format!(
                "Reuse existing EFI partition (no format): {}",
                format_partition_label(efi)
            ));
        }

        let idx = select_simple("EFI System Partition (FAT32) handling:", &choices, 0)?;
        if let Some(efi) = idx.checked_sub(1).and_then(|i| reusable_efis.get(i)) {
            return Ok(EfiStrategy::ReuseExisting {
                part_path: efi.path.clone(),
            });
        }
    }

    Ok(EfiStrategy::CreateNew {
        disk: wiped_disk.path.clone(),
        size_mib: DEFAULT_EFI_SIZE_MIB,
    })
}

fn build_portable_plan(disks: &[BlockDevice], is_uefi: bool) -> Result<Option<DiskPlan>> {
    let labels: Vec<String> = disks.iter().map(format_disk_label).collect();
    let default_idx = disks.iter().position(BlockDevice::is_usb).unwrap_or(0);

    let disk_idx = match select_menu(
        "Select USB flash drive / portable target disk:",
        &labels,
        default_idx,
        true,
    )? {
        MenuOutcome::Selected(i) => i,
        MenuOutcome::ManualShell => {
            open_manual_shell(None)?;
            return Ok(None);
        }
        MenuOutcome::Back => return Ok(None),
    };

    let usb_disk = disks
        .get(disk_idx)
        .context("Selected USB disk index out of bounds")?;
    if !usb_disk.is_usb() {
        print_warn(&format!(
            "{} is not flagged as a removable USB device!",
            usb_disk.path
        ));
        if !confirm(
            "Are you sure you want to install Portable Arch on this internal disk?",
            false,
        )? {
            return Ok(None);
        }
    }

    let fs_choices = vec![
        "EXT4 without journal (-O ^has_journal) - maximum compatibility".to_string(),
        "F2FS - Flash-Friendly File System".to_string(),
    ];
    let fs_idx = select_simple("Select root filesystem for portable USB:", &fs_choices, 0)?;
    let fs = if fs_idx == 0 {
        Filesystem::Ext4NoJournal
    } else {
        Filesystem::F2fs
    };

    Ok(Some(plan_portable_usb(usb_disk, fs, is_uefi)))
}

fn review_and_apply_plan(cfg: &mut InstallConfig, plan: DiskPlan) -> Result<bool> {
    print_disk_plan_simulation(&plan);

    if !confirm("Do you want to apply this simulated disk plan?", false)? {
        print_info("Disk plan canceled. Returning to partitioning menu.");
        return Ok(false);
    }

    let expected_phrase = match plan.target_disks_to_wipe.as_slice() {
        [single] => single.trim_start_matches("/dev/").to_string(),
        _ => "WIPE-DISKS".to_string(),
    };

    if !confirm_typed_phrase(
        &format!(
            "FINAL WARNING: This will permanently erase {}",
            plan.target_disks_to_wipe.join(", ")
        ),
        &expected_phrase,
    )? {
        print_warn("Confirmation phrase mismatch. Aborting disk write.");
        return Ok(false);
    }

    execute_disk_plan(&plan, cfg.dry_run)?;
    cfg.portable = plan.portable;
    cfg.disk_plan = Some(plan);
    print_ok("Disk layout applied and mounted on /mnt.");
    Ok(true)
}

fn run_manual_tool_flow(
    cfg: &mut InstallConfig,
    mode: PartitionMode,
    disks: &[BlockDevice],
    is_uefi: bool,
) -> Result<bool> {
    let labels: Vec<String> = disks.iter().map(format_disk_label).collect();
    let idx = select_simple("Select disk to open in partitioner:", &labels, 0)?;
    let disk = disks
        .get(idx)
        .context("Selected disk index out of bounds")?;

    if cfg.dry_run {
        print_info(&format!("[DRY-RUN] Would open {mode:?} on {}", disk.path));
    } else {
        run_interactive_partitioner(mode, &disk.path)?;
    }

    print_info(
        "Reminder: When partitioning manually, format and mount your root at /mnt, EFI at /mnt/boot/efi, and optional /home at /mnt/home.",
    );

    if confirm(
        "Open manual shell now to format and mount partitions onto /mnt?",
        true,
    )? {
        open_manual_shell(None)?;
    }

    let mount_question = if is_uefi {
        "Are /mnt and /mnt/boot/efi formatted and mounted, ready to continue?"
    } else {
        "Is /mnt formatted and mounted (and a 2 MiB bios_grub partition created if using GPT), ready to continue?"
    };
    let ready = confirm(mount_question, false)?;

    if ready {
        cfg.portable = confirm(
            "Is this a portable USB installation (--removable GRUB)?",
            false,
        )?;
    }
    Ok(ready)
}
