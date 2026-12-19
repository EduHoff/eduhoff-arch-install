//! Auxiliar functions to summuary information in the terminal

use crate::core::config::{DotfilesSource, InstallConfig};
use crate::core::hardware::HardwareReport;
use crate::core::storage::{BlockDevice, DiskAction, DiskPlan, PartitionRole};
use crate::ui::theme;

/// Display basic hardware information
pub fn print_hardware_report(hw: &HardwareReport) {
    println!("  Architecture : {}", hw.arch);
    println!("  Total RAM    : {} MiB", hw.ram_mib);
    println!(
        "  Firmware     : {}",
        if hw.is_uefi {
            format!("UEFI ({}-bit)", hw.uefi_bits.unwrap_or(64))
        } else {
            "BIOS / Legacy".to_string()
        }
    );
    println!("  CPU Vendor   : {:?}", hw.cpu_vendor);
    println!("  GPU Vendor   : {:?}", hw.gpu_vendor);
    println!("  Disks Found  : {}", hw.disk_count);
    println!(
        "  Internet     : {}",
        if hw.has_internet { "Online" } else { "Offline" }
    );
}

#[must_use]
pub fn format_disk_label(disk: &BlockDevice) -> String {
    let model = disk.model.as_deref().unwrap_or("Unknown model").trim();
    let bus = disk.tran.as_deref().unwrap_or("-");
    let usb_tag = if disk.is_usb() {
        " [USB/Removable]"
    } else {
        ""
    };
    format!(
        "{} ({:.1} MiB) - {} [{}]{}",
        disk.path,
        disk.size_mib(),
        model,
        bus,
        usb_tag
    )
}

#[must_use]
pub fn format_partition_label(part: &BlockDevice) -> String {
    let fs = part.fstype.as_deref().unwrap_or("unformatted");
    let label = part.label.as_deref().unwrap_or("-");
    let efi = if part.is_efi_partition() {
        " [EFI]"
    } else {
        ""
    };
    format!(
        "{} ({:.1} MiB) | fs: {} | label: {}{}",
        part.path,
        part.size_mib(),
        fs,
        label,
        efi
    )
}

pub fn print_disk_inventory(devices: &[BlockDevice]) {
    println!();
    println!("Detected Storage Devices:");
    for dev in devices.iter().filter(|d| d.is_disk()) {
        println!("  * {}", format_disk_label(dev));
        for part in &dev.children {
            println!("      └─ {}", format_partition_label(part));
        }
    }
    println!();
}

pub fn print_disk_plan_simulation(plan: &DiskPlan) {
    theme::print_danger_box(&[
        "DISK OPERATION SIMULATION - REVIEW CAREFULLY",
        "Check every target below before confirming any write.",
    ]);

    println!("Mode     : {:?}", plan.mode);
    println!(
        "Portable : {}",
        if plan.portable {
            "Yes (USB optimized)"
        } else {
            "No"
        }
    );
    println!(
        "Boot     : {}",
        plan.efi_part
            .as_deref()
            .unwrap_or("BIOS/Legacy (2 MiB bios_grub)")
    );
    println!("Root     : {}", plan.root_part);
    println!(
        "Home     : {}",
        plan.home_part.as_deref().unwrap_or("(inside root)")
    );

    println!();
    println!("Data Impact Analysis:");
    println!(
        "  {:<18} {:<12} {:<14} {:<12} NOTE",
        "TARGET", "CURRENT FS", "LABEL", "STATUS"
    );
    println!("  {}", "-".repeat(78));

    for entry in &plan.impacts {
        let status = if entry.destroyed {
            "DESTROYED"
        } else {
            "PRESERVED"
        };
        println!(
            "  {:<18} {:<12} {:<14} {:<12} {}",
            entry.target, entry.current_fs, entry.label, status, entry.note
        );
    }

    println!();
    println!("Planned Operations ({} steps):", plan.actions.len());
    for (idx, action) in plan.actions.iter().enumerate() {
        println!("  {:>2}. {}", idx + 1, describe_action(action));
    }
    println!();
}

fn describe_action(action: &DiskAction) -> String {
    match action {
        DiskAction::WipeAndCreateGpt { disk } => {
            format!("WIPE partition table on {disk} and create fresh GPT")
        }
        DiskAction::CreatePartition {
            disk,
            part_num,
            name,
            start,
            end,
            role,
        } => {
            let tag = match role {
                PartitionRole::Efi => " [ESP/EFI]",
                PartitionRole::BiosBoot => " [BIOS_GRUB]",
                PartitionRole::Normal => "",
            };
            format!("CREATE partition #{part_num} '{name}' on {disk} ({start} -> {end}){tag}")
        }
        DiskAction::Format {
            part_path,
            fs,
            label,
        } => {
            format!("FORMAT {part_path} as {} (label: {label})", fs.label())
        }
        DiskAction::CreateBtrfsSubvolumes {
            part_path,
            subvolumes,
        } => {
            format!(
                "CREATE BTRFS subvolumes on {part_path}: {}",
                subvolumes.join(", ")
            )
        }
        DiskAction::Mount {
            source,
            target,
            options,
        } => match options {
            Some(opts) => format!("MOUNT {source} -> {target} (options: {opts})"),
            None => format!("MOUNT {source} -> {target}"),
        },
        DiskAction::PreserveExisting {
            part_path,
            mount_target,
            reason,
        } => {
            format!("PRESERVE {part_path} -> {mount_target} ({reason})")
        }
    }
}

pub fn print_install_summary(cfg: &InstallConfig) {
    println!();
    println!("Installation Summary:");
    println!("  Target Mount : {}", cfg.target_mount.display());
    println!("  Dry-Run      : {}", cfg.dry_run);
    println!("  Portable USB : {}", cfg.portable);
    println!("  Username     : {}", cfg.user.username);
    println!("  Hostname     : {}", cfg.user.hostname);
    println!("  Keymap       : {}", cfg.user.keymap);
    println!("  Timezone     : {}", cfg.user.timezone);
    println!("  Locale       : {}", cfg.user.locale);
    println!(
        "  Swap         : {} MiB (hibernation: {})",
        cfg.user.swap_mib, cfg.user.hibernation
    );
    println!(
        "  Root Pass    : {}",
        if cfg.user.same_root_password {
            "Same as user password"
        } else {
            "Custom password"
        }
    );

    match &cfg.dotfiles {
        DotfilesSource::GitHub(url) => println!("  Dotfiles     : GitHub ({url})"),
        DotfilesSource::LocalPath(p) => println!("  Dotfiles     : Local ({})", p.display()),
        DotfilesSource::Skip => println!("  Dotfiles     : Skipped"),
    }

    if let Some(home) = &cfg.user.existing_home_part {
        theme::print_ok(&format!("Existing /home preserved: {home}"));
    }

    if cfg.selected_post_scripts.is_empty() {
        theme::print_warn("No Phase 2 post-install scripts selected.");
    } else {
        theme::print_info(&format!(
            "Phase 2 scripts scheduled ({}):",
            cfg.selected_post_scripts.len()
        ));
        for script in &cfg.selected_post_scripts {
            println!("    - {}", script.display());
        }
    }
    println!();
}
