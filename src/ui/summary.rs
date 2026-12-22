//! Auxiliar functions to summuary information in the terminal

use crate::core::config::{DotfilesSource, InstallConfig};
use crate::core::hardware::HardwareReport;
use crate::core::storage::{BlockDevice, DiskAction, DiskPlan, PartitionRole};
use crate::ui::theme;

const MIB_PER_GIB: u64 = 1024;
const MIB_PER_TIB: u64 = 1024 * MIB_PER_GIB;

fn format_scaled(mib: u64, unit_mib: u64, unit: &str) -> String {
    let mib_wide = u128::from(mib);
    let unit_wide = u128::from(unit_mib);
    let tenths = (mib_wide * 10 + unit_wide / 2) / unit_wide;
    let whole = tenths / 10;
    let frac = tenths % 10;

    if frac == 0 {
        format!("{mib} MiB [{whole} {unit}]")
    } else {
        format!("{mib} MiB [{whole}.{frac} {unit}]")
    }
}

#[must_use]
pub fn format_mib(mib: u64) -> String {
    if mib < MIB_PER_GIB {
        format!("{mib} MiB")
    } else if mib < MIB_PER_TIB {
        format_scaled(mib, MIB_PER_GIB, "GiB")
    } else {
        format_scaled(mib, MIB_PER_TIB, "TiB")
    }
}

/// Display basic hardware information
pub fn print_hardware_report(hw: &HardwareReport) {
    println!("  Architecture : {}", hw.arch);
    println!("  Total RAM    : {}", format_mib(hw.ram_mib));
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
        "{} ({}) - {} [{}]{}",
        disk.path,
        format_mib(disk.size_mib()),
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
        "{} ({}) | fs: {} | label: {}{}",
        part.path,
        format_mib(part.size_mib()),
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

    if theme::is_dry_run() {
        theme::print_dry_run("Preview only: targets marked DESTROYED will NOT be modified.");
        println!();
    }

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
        "  Swap         : {} (hibernation: {})",
        format_mib(cfg.user.swap_mib),
        cfg.user.hibernation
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

#[cfg(test)]
mod tests {
    use super::format_mib;

    #[test]
    fn formats_sub_gib_values_in_mib_only() {
        assert_eq!(format_mib(0), "0 MiB");
        assert_eq!(format_mib(512), "512 MiB");
        assert_eq!(format_mib(1023), "1023 MiB");
    }

    #[test]
    fn formats_gib_values_with_rounding() {
        assert_eq!(format_mib(1024), "1024 MiB [1 GiB]");
        assert_eq!(format_mib(8192), "8192 MiB [8 GiB]");
        assert_eq!(format_mib(46_791), "46791 MiB [45.7 GiB]");
        assert_eq!(format_mib(953_869), "953869 MiB [931.5 GiB]");
    }

    #[test]
    fn formats_tib_values_with_rounding() {
        assert_eq!(format_mib(1_048_576), "1048576 MiB [1 TiB]");
        assert_eq!(format_mib(1_572_864), "1572864 MiB [1.5 TiB]");
        assert_eq!(format_mib(1_907_348), "1907348 MiB [1.8 TiB]");
        assert_eq!(format_mib(2_097_152), "2097152 MiB [2 TiB]");
    }
}
