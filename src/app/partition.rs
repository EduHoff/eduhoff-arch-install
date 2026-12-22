use anyhow::{Context, Result};

use crate::app::wizard::StepNav;
use crate::core::config::InstallConfig;
use crate::core::storage::{
    self, BlockDevice, DEFAULT_EFI_SIZE_MIB, DiskPlan, EfiStrategy, Filesystem, PartitionMode,
};
use crate::sys::{disk, exe, probe};
use crate::ui::prompts::{self, MenuOptions, MenuOutcome};
use crate::ui::{summary, theme};

pub fn run(cfg: &mut InstallConfig, is_uefi: bool) -> Result<StepNav> {
    theme::print_section("4 / 6", "Disk Partitioning & Formatting");

    loop {
        if let Some(existing_plan) = cfg.disk_plan.clone() {
            if cfg.dry_run {
                theme::print_dry_run(&format!(
                    "Simulated disk layout is already queued (root: {}). Nothing is mounted on /mnt.",
                    existing_plan.root_part
                ));
            } else {
                theme::print_info(&format!(
                    "Disk layout is already applied and mounted on /mnt (root: {}).",
                    existing_plan.root_part
                ));
            }

            let keep_choices = if cfg.dry_run {
                vec![
                    "Keep current simulated layout and continue to Step 5".to_string(),
                    "Clear simulated layout and re-partition from scratch".to_string(),
                ]
            } else {
                vec![
                    "Keep current layout mounted at /mnt and continue to Step 5".to_string(),
                    "Unmount /mnt and re-partition from scratch".to_string(),
                ]
            };

            match prompts::select_menu(
                "Disk already configured. What do you want to do?",
                &keep_choices,
                MenuOptions::default(),
            )? {
                MenuOutcome::Selected(0) => return Ok(StepNav::Next),
                MenuOutcome::Selected(1) => {
                    if cfg.dry_run {
                        theme::print_dry_run(
                            "Cleared simulated disk layout. Nothing was unmounted.",
                        );
                    } else {
                        for disk in &existing_plan.target_disks_to_wipe {
                            disk::release_disk_before_wipe(disk, "/mnt");
                        }
                        theme::print_ok("Unmounted /mnt. You can now choose a new disk layout.");
                    }
                    cfg.disk_plan = None;
                }
                MenuOutcome::Back => return Ok(StepNav::Back),
                MenuOutcome::Exit => return Ok(StepNav::Exit),
                MenuOutcome::Selected(_) => continue,
            }
        }

        let devices = probe::list_block_devices()?;
        let disks: Vec<BlockDevice> = devices.iter().filter(|d| d.is_disk()).cloned().collect();

        if disks.is_empty() {
            theme::print_warn("No block disks detected. Opening manual shell or retrying...");
            exe::open_manual_shell(None)?;
            continue;
        }

        summary::print_disk_inventory(&devices);

        let mode_items = vec![
            "EduHoff Recommended (BTRFS root with subvolumes + EXT4 /home)".to_string(),
            "Portable USB Arch (flash-optimized: no journal / F2FS + --removable GRUB)".to_string(),
            "cfdisk (visual ncurses partitioner - MBR/GPT)".to_string(),
            "cgdisk (visual ncurses partitioner - GPT focused)".to_string(),
            "fdisk (classic CLI partitioner)".to_string(),
        ];

        match prompts::select_menu(
            "Choose partitioning strategy:",
            &mode_items,
            MenuOptions::default(),
        )? {
            MenuOutcome::Back => return Ok(StepNav::Back),
            MenuOutcome::Exit => return Ok(StepNav::Exit),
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

    let opts = MenuOptions {
        allow_exit: false,
        ..Default::default()
    };

    let layout_idx =
        match prompts::select_menu("Select EduHoff disk layout:", &layout_choices, opts)? {
            MenuOutcome::Selected(i) => i,
            MenuOutcome::Back => return Ok(None),
            MenuOutcome::Exit => unreachable!("Exit is not allowed"),
        };

    let is_dual = disks.len() >= 2 && layout_idx == 0;
    let disk_labels: Vec<String> = disks.iter().map(summary::format_disk_label).collect();

    if is_dual {
        let sys_idx = prompts::select_simple(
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
            .map(summary::format_disk_label)
            .collect();
        let home_idx = prompts::select_simple("Select /HOME disk (EXT4):", &home_labels, 0)?;
        let home_disk = home_candidates
            .get(home_idx)
            .copied()
            .context("Selected /home disk index out of bounds")?;

        let (format_home, preserved_home_part) =
            if let Some(existing) = &cfg.user.existing_home_part {
                theme::print_ok(&format!(
                    "Preserving previously selected /home partition: {existing}"
                ));
                (false, Some(existing.as_str()))
            } else {
                let wipe_home = prompts::confirm(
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
        Ok(Some(storage::plan_eduhoff_dual_disk(
            sys_disk,
            home_disk,
            efi,
            format_home,
            preserved_home_part,
        )))
    } else {
        let sys_idx = prompts::select_simple("Select target disk:", &disk_labels, 0)?;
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

            let total_fmt = summary::format_mib(total_mib);
            let max_fmt = summary::format_mib(max_root_mib);
            let min_fmt = summary::format_mib(1024);

            loop {
                let chosen = prompts::input_size_mib(
                    &format!(
                        "Root (BTRFS) partition size (e.g. 100G, 102400M; total: {total_fmt}; max: {max_fmt}; remainder -> EXT4 /home)"
                    ),
                    default_root_mib,
                )?;
                if (1024..=max_root_mib).contains(&chosen) {
                    break chosen;
                }
                theme::print_warn(&format!(
                    "Enter a value between {min_fmt} and {max_fmt} so /home still has space."
                ));
            }
        };

        Ok(Some(storage::plan_eduhoff_single_disk(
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
    let reusable_efis: Vec<&BlockDevice> = storage::find_efi_partitions(all_devices)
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
                summary::format_partition_label(efi)
            ));
        }

        let idx = prompts::select_simple("EFI System Partition (FAT32) handling:", &choices, 0)?;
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
    let labels: Vec<String> = disks.iter().map(summary::format_disk_label).collect();
    let default_idx = disks.iter().position(BlockDevice::is_usb).unwrap_or(0);

    let opts = MenuOptions {
        default: default_idx,
        allow_exit: false,
        ..Default::default()
    };

    let disk_idx = match prompts::select_menu(
        "Select USB flash drive / portable target disk:",
        &labels,
        opts,
    )? {
        MenuOutcome::Selected(i) => i,
        MenuOutcome::Back => return Ok(None),
        MenuOutcome::Exit => unreachable!("Exit is not allowed"),
    };

    let usb_disk = disks
        .get(disk_idx)
        .context("Selected USB disk index out of bounds")?;
    if !usb_disk.is_usb() {
        theme::print_warn(&format!(
            "{} is not flagged as a removable USB device!",
            usb_disk.path
        ));
        if !prompts::confirm(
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
    let fs_idx =
        prompts::select_simple("Select root filesystem for portable USB:", &fs_choices, 0)?;
    let fs = if fs_idx == 0 {
        Filesystem::Ext4NoJournal
    } else {
        Filesystem::F2fs
    };

    Ok(Some(storage::plan_portable_usb(usb_disk, fs, is_uefi)))
}

fn review_and_apply_plan(cfg: &mut InstallConfig, plan: DiskPlan) -> Result<bool> {
    summary::print_disk_plan_simulation(&plan);

    if cfg.dry_run {
        theme::print_dry_run(
            "Simulation mode active: confirming will NOT erase or modify any disk.",
        );
    }

    let confirm_msg = if cfg.dry_run {
        "[DRY-RUN] Simulate applying this disk plan?"
    } else {
        "Do you want to apply this simulated disk plan?"
    };

    if !prompts::confirm(confirm_msg, false)? {
        theme::print_info("Disk plan canceled. Returning to partitioning menu.");
        return Ok(false);
    }

    let expected_phrase = match plan.target_disks_to_wipe.as_slice() {
        [single] => single.trim_start_matches("/dev/").to_string(),
        _ => "WIPE-DISKS".to_string(),
    };

    let warning_prefix = if cfg.dry_run { "[DRY-RUN] " } else { "" };
    if !prompts::confirm_typed_phrase(
        &format!(
            "{warning_prefix}FINAL WARNING: This will permanently erase {}",
            plan.target_disks_to_wipe.join(", ")
        ),
        &expected_phrase,
    )? {
        theme::print_warn("Confirmation phrase mismatch. Aborting disk write.");
        return Ok(false);
    }

    disk::execute_disk_plan(&plan, cfg.dry_run)?;
    cfg.portable = plan.portable;
    cfg.disk_plan = Some(plan);

    if cfg.dry_run {
        theme::print_dry_run("Simulated disk layout accepted. No disk was modified.");
    } else {
        theme::print_ok("Disk layout applied and mounted on /mnt.");
    }

    Ok(true)
}

fn run_manual_tool_flow(
    cfg: &mut InstallConfig,
    mode: PartitionMode,
    disks: &[BlockDevice],
    is_uefi: bool,
) -> Result<bool> {
    let labels: Vec<String> = disks.iter().map(summary::format_disk_label).collect();
    let idx = prompts::select_simple("Select disk to open in partitioner:", &labels, 0)?;
    let disk = disks
        .get(idx)
        .context("Selected disk index out of bounds")?;

    if cfg.dry_run {
        theme::print_dry_run(&format!("Would open {mode:?} on {}", disk.path));
    } else {
        disk::run_interactive_partitioner(mode, &disk.path)?;
    }

    theme::print_info(
        "Reminder: When partitioning manually, format and mount your root at /mnt, EFI at /mnt/boot/efi, and optional /home at /mnt/home.",
    );

    if prompts::confirm(
        "Open manual shell now to format and mount partitions onto /mnt?",
        true,
    )? {
        exe::open_manual_shell(None)?;
    }

    let mount_question = if cfg.dry_run {
        "[DRY-RUN] Continue as if /mnt were formatted and mounted?"
    } else if is_uefi {
        "Are /mnt and /mnt/boot/efi formatted and mounted, ready to continue?"
    } else {
        "Is /mnt formatted and mounted (and a 2 MiB bios_grub partition created if using GPT), ready to continue?"
    };
    let ready = prompts::confirm(mount_question, false)?;

    if ready {
        cfg.portable = prompts::confirm(
            "Is this a portable USB installation (--removable GRUB)?",
            false,
        )?;
    }
    Ok(ready)
}
