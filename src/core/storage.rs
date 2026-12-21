use serde::Deserialize;

pub const DEFAULT_EFI_SIZE_MIB: u64 = 512;

pub const DEFAULT_BTRFS_SUBVOLUMES: &[(&str, &str)] = &[
    ("@", "/"),
    ("@var_log", "/var/log"),
    ("@pkg", "/var/cache/pacman/pkg"),
    ("@snapshots", "/.snapshots"),
];

const EFI_PARTTYPE_GUID: &str = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b";

#[derive(Debug, Clone, Deserialize)]
pub struct LsblkOutput {
    #[serde(default)]
    pub blockdevices: Vec<BlockDevice>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BlockDevice {
    pub name: String,
    pub path: String,
    #[serde(rename = "type")]
    pub dev_type: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub fstype: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub mountpoint: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub tran: Option<String>,
    #[serde(default)]
    pub rm: bool,
    #[serde(default)]
    pub parttype: Option<String>,
    #[serde(default)]
    pub children: Vec<BlockDevice>,
}

impl BlockDevice {
    #[must_use]
    pub fn is_disk(&self) -> bool {
        self.dev_type == "disk" && !self.name.starts_with("loop") && !self.name.starts_with("zram")
    }

    #[must_use]
    pub fn is_usb(&self) -> bool {
        self.rm
            || self
                .tran
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case("usb"))
    }

    #[must_use]
    pub fn size_mib(&self) -> u64 {
        self.size / (1024 * 1024)
    }

    #[must_use]
    pub fn is_efi_partition(&self) -> bool {
        if let Some(pt) = self.parttype.as_deref()
            && (pt.eq_ignore_ascii_case(EFI_PARTTYPE_GUID) || pt.eq_ignore_ascii_case("0xef"))
        {
            return true;
        }

        let is_vfat = self
            .fstype
            .as_deref()
            .is_some_and(|fs| fs.eq_ignore_ascii_case("vfat"));
        let efi_mount = self
            .mountpoint
            .as_deref()
            .is_some_and(|mp| mp == "/boot/efi" || mp == "/efi");

        is_vfat && efi_mount
    }
}

pub fn parse_lsblk_json(raw: &str) -> Result<Vec<BlockDevice>, serde_json::Error> {
    let parsed: LsblkOutput = serde_json::from_str(raw)?;
    Ok(parsed.blockdevices)
}

#[must_use]
pub fn partition_path(disk_path: &str, part_num: u8) -> String {
    if disk_path.chars().last().is_some_and(|c| c.is_ascii_digit()) {
        format!("{disk_path}p{part_num}")
    } else {
        format!("{disk_path}{part_num}")
    }
}

#[must_use]
pub fn find_efi_partitions(devices: &[BlockDevice]) -> Vec<&BlockDevice> {
    devices
        .iter()
        .flat_map(|d| d.children.iter())
        .filter(|p| p.is_efi_partition())
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartitionMode {
    EduHoffRecommended,
    PortableUsb,
    Cfdisk,
    Cgdisk,
    Fdisk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filesystem {
    Fat32,
    Btrfs,
    Ext4,
    Ext4NoJournal,
    F2fs,
}

impl Filesystem {
    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Filesystem::Fat32 => "FAT32",
            Filesystem::Btrfs => "BTRFS",
            Filesystem::Ext4 => "EXT4",
            Filesystem::Ext4NoJournal => "EXT4 (no journal)",
            Filesystem::F2fs => "F2FS",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartitionRole {
    Efi,
    BiosBoot,
    Normal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EfiStrategy {
    CreateNew { disk: String, size_mib: u64 },
    ReuseExisting { part_path: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiskAction {
    WipeAndCreateGpt {
        disk: String,
    },
    CreatePartition {
        disk: String,
        part_num: u8,
        name: String,
        start: String,
        end: String,
        role: PartitionRole,
    },
    Format {
        part_path: String,
        fs: Filesystem,
        label: String,
    },
    CreateBtrfsSubvolumes {
        part_path: String,
        subvolumes: Vec<String>,
    },
    Mount {
        source: String,
        target: String,
        options: Option<String>,
    },
    PreserveExisting {
        part_path: String,
        mount_target: String,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImpactEntry {
    pub target: String,
    pub current_fs: String,
    pub label: String,
    pub destroyed: bool,
    pub note: String,
}

#[derive(Debug, Clone)]
pub struct DiskPlan {
    pub mode: PartitionMode,
    pub portable: bool,
    pub target_disks_to_wipe: Vec<String>,
    pub efi_part: Option<String>,
    pub root_part: String,
    pub home_part: Option<String>,
    pub actions: Vec<DiskAction>,
    pub impacts: Vec<ImpactEntry>,
}

fn collect_wipe_impacts(disk: &BlockDevice) -> Vec<ImpactEntry> {
    if disk.children.is_empty() {
        return vec![ImpactEntry {
            target: disk.path.clone(),
            current_fs: disk.fstype.clone().unwrap_or_else(|| "none".into()),
            label: disk.label.clone().unwrap_or_else(|| "-".into()),
            destroyed: true,
            note: "Entire disk partition table will be wiped".into(),
        }];
    }

    disk.children
        .iter()
        .map(|part| ImpactEntry {
            target: part.path.clone(),
            current_fs: part.fstype.clone().unwrap_or_else(|| "unknown".into()),
            label: part.label.clone().unwrap_or_else(|| "-".into()),
            destroyed: true,
            note: format!("Partition on {} will be wiped", disk.path),
        })
        .collect()
}

fn push_boot_partition(
    actions: &mut Vec<DiskAction>,
    impacts: &mut Vec<ImpactEntry>,
    disk_path: &str,
    next_part: &mut u8,
    start_mib: &mut u64,
    efi: Option<EfiStrategy>,
) -> Option<String> {
    match efi {
        Some(EfiStrategy::CreateNew { size_mib, .. }) => {
            let p_num = *next_part;
            *next_part += 1;
            let end_mib = *start_mib + size_mib;
            let p_path = partition_path(disk_path, p_num);

            actions.push(DiskAction::CreatePartition {
                disk: disk_path.to_string(),
                part_num: p_num,
                name: "EFI".into(),
                start: format!("{}MiB", *start_mib),
                end: format!("{end_mib}MiB"),
                role: PartitionRole::Efi,
            });
            actions.push(DiskAction::Format {
                part_path: p_path.clone(),
                fs: Filesystem::Fat32,
                label: "EFI".into(),
            });
            *start_mib = end_mib;
            Some(p_path)
        }
        Some(EfiStrategy::ReuseExisting { part_path }) => {
            actions.push(DiskAction::PreserveExisting {
                part_path: part_path.clone(),
                mount_target: "/boot/efi".into(),
                reason: "Existing EFI partition reused without formatting".into(),
            });
            impacts.push(ImpactEntry {
                target: part_path.clone(),
                current_fs: "vfat".into(),
                label: "EFI".into(),
                destroyed: false,
                note: "Will be mounted at /boot/efi without data loss".into(),
            });
            Some(part_path)
        }
        None => {
            let p_num = *next_part;
            *next_part += 1;
            let end_mib = *start_mib + 2;

            actions.push(DiskAction::CreatePartition {
                disk: disk_path.to_string(),
                part_num: p_num,
                name: "BIOS_BOOT".into(),
                start: format!("{}MiB", *start_mib),
                end: format!("{end_mib}MiB"),
                role: PartitionRole::BiosBoot,
            });
            *start_mib = end_mib;
            None
        }
    }
}

#[must_use]
pub fn plan_eduhoff_single_disk(
    disk: &BlockDevice,
    root_size_mib: u64,
    efi: Option<EfiStrategy>,
    existing_home_part: Option<&str>,
) -> DiskPlan {
    let mut actions = Vec::new();
    let mut impacts = collect_wipe_impacts(disk);
    let mut next_part: u8 = 1;
    let mut start_mib: u64 = 1;

    actions.push(DiskAction::WipeAndCreateGpt {
        disk: disk.path.clone(),
    });

    let efi_part = push_boot_partition(
        &mut actions,
        &mut impacts,
        &disk.path,
        &mut next_part,
        &mut start_mib,
        efi,
    );

    let root_part_num = next_part;
    next_part += 1;
    let root_part = partition_path(&disk.path, root_part_num);
    let root_end = if existing_home_part.is_some() {
        "100%".to_string()
    } else {
        format!("{}MiB", start_mib + root_size_mib)
    };

    actions.push(DiskAction::CreatePartition {
        disk: disk.path.clone(),
        part_num: root_part_num,
        name: "ARCH_ROOT".into(),
        start: format!("{start_mib}MiB"),
        end: root_end.clone(),
        role: PartitionRole::Normal,
    });
    actions.push(DiskAction::Format {
        part_path: root_part.clone(),
        fs: Filesystem::Btrfs,
        label: "ARCH_ROOT".into(),
    });
    actions.push(DiskAction::CreateBtrfsSubvolumes {
        part_path: root_part.clone(),
        subvolumes: DEFAULT_BTRFS_SUBVOLUMES
            .iter()
            .map(|(s, _)| (*s).to_string())
            .collect(),
    });

    let home_part = if let Some(existing_home) = existing_home_part {
        actions.push(DiskAction::PreserveExisting {
            part_path: existing_home.to_string(),
            mount_target: "/home".into(),
            reason: "Existing /home partition preserved".into(),
        });
        impacts.push(ImpactEntry {
            target: existing_home.to_string(),
            current_fs: "existing".into(),
            label: "HOME".into(),
            destroyed: false,
            note: "Will be mounted at /home without formatting".into(),
        });
        Some(existing_home.to_string())
    } else {
        let home_num = next_part;
        let hp = partition_path(&disk.path, home_num);
        actions.push(DiskAction::CreatePartition {
            disk: disk.path.clone(),
            part_num: home_num,
            name: "ARCH_HOME".into(),
            start: root_end,
            end: "100%".into(),
            role: PartitionRole::Normal,
        });
        actions.push(DiskAction::Format {
            part_path: hp.clone(),
            fs: Filesystem::Ext4,
            label: "ARCH_HOME".into(),
        });
        Some(hp)
    };

    append_standard_mounts(
        &mut actions,
        &root_part,
        efi_part.as_deref(),
        home_part.as_deref(),
        true,
    );

    DiskPlan {
        mode: PartitionMode::EduHoffRecommended,
        portable: false,
        target_disks_to_wipe: vec![disk.path.clone()],
        efi_part,
        root_part,
        home_part,
        actions,
        impacts,
    }
}

pub fn plan_eduhoff_dual_disk(
    sys_disk: &BlockDevice,
    home_disk: &BlockDevice,
    efi: Option<EfiStrategy>,
    format_home_disk: bool,
    existing_home_part: Option<&str>,
) -> DiskPlan {
    let mut actions = Vec::new();
    let mut impacts = collect_wipe_impacts(sys_disk);
    let mut disks_to_wipe = vec![sys_disk.path.clone()];
    let mut next_sys_part: u8 = 1;
    let mut start_mib: u64 = 1;

    actions.push(DiskAction::WipeAndCreateGpt {
        disk: sys_disk.path.clone(),
    });

    let efi_part = push_boot_partition(
        &mut actions,
        &mut impacts,
        &sys_disk.path,
        &mut next_sys_part,
        &mut start_mib,
        efi,
    );

    let root_part = partition_path(&sys_disk.path, next_sys_part);
    actions.push(DiskAction::CreatePartition {
        disk: sys_disk.path.clone(),
        part_num: next_sys_part,
        name: "ARCH_ROOT".into(),
        start: format!("{start_mib}MiB"),
        end: "100%".into(),
        role: PartitionRole::Normal,
    });
    actions.push(DiskAction::Format {
        part_path: root_part.clone(),
        fs: Filesystem::Btrfs,
        label: "ARCH_ROOT".into(),
    });
    actions.push(DiskAction::CreateBtrfsSubvolumes {
        part_path: root_part.clone(),
        subvolumes: DEFAULT_BTRFS_SUBVOLUMES
            .iter()
            .map(|(s, _)| (*s).to_string())
            .collect(),
    });

    let home_part = if format_home_disk {
        disks_to_wipe.push(home_disk.path.clone());
        impacts.extend(collect_wipe_impacts(home_disk));

        let hp = partition_path(&home_disk.path, 1);
        actions.push(DiskAction::WipeAndCreateGpt {
            disk: home_disk.path.clone(),
        });
        actions.push(DiskAction::CreatePartition {
            disk: home_disk.path.clone(),
            part_num: 1,
            name: "ARCH_HOME".into(),
            start: "1MiB".into(),
            end: "100%".into(),
            role: PartitionRole::Normal,
        });
        actions.push(DiskAction::Format {
            part_path: hp.clone(),
            fs: Filesystem::Ext4,
            label: "ARCH_HOME".into(),
        });
        Some(hp)
    } else {
        let preserved = existing_home_part
            .map_or_else(|| partition_path(&home_disk.path, 1), ToString::to_string);
        actions.push(DiskAction::PreserveExisting {
            part_path: preserved.clone(),
            mount_target: "/home".into(),
            reason: "Existing /home partition preserved".into(),
        });
        impacts.push(ImpactEntry {
            target: preserved.clone(),
            current_fs: "ext4".into(),
            label: "HOME".into(),
            destroyed: false,
            note: "Will be mounted at /home without formatting".into(),
        });
        Some(preserved)
    };

    append_standard_mounts(
        &mut actions,
        &root_part,
        efi_part.as_deref(),
        home_part.as_deref(),
        true,
    );

    DiskPlan {
        mode: PartitionMode::EduHoffRecommended,
        portable: false,
        target_disks_to_wipe: disks_to_wipe,
        efi_part,
        root_part,
        home_part,
        actions,
        impacts,
    }
}

#[must_use]
pub fn plan_portable_usb(usb_disk: &BlockDevice, fs: Filesystem, is_uefi: bool) -> DiskPlan {
    let mut actions = Vec::new();
    let impacts = collect_wipe_impacts(usb_disk);

    actions.push(DiskAction::WipeAndCreateGpt {
        disk: usb_disk.path.clone(),
    });

    let (efi_part, root_start) = if is_uefi {
        let ep = partition_path(&usb_disk.path, 1);
        actions.push(DiskAction::CreatePartition {
            disk: usb_disk.path.clone(),
            part_num: 1,
            name: "EFI_USB".into(),
            start: "1MiB".into(),
            end: "513MiB".into(),
            role: PartitionRole::Efi,
        });
        actions.push(DiskAction::Format {
            part_path: ep.clone(),
            fs: Filesystem::Fat32,
            label: "EFI_USB".into(),
        });
        (Some(ep), "513MiB")
    } else {
        actions.push(DiskAction::CreatePartition {
            disk: usb_disk.path.clone(),
            part_num: 1,
            name: "BIOS_BOOT".into(),
            start: "1MiB".into(),
            end: "3MiB".into(),
            role: PartitionRole::BiosBoot,
        });
        (None, "3MiB")
    };

    let root_part = partition_path(&usb_disk.path, 2);
    actions.push(DiskAction::CreatePartition {
        disk: usb_disk.path.clone(),
        part_num: 2,
        name: "ARCH_PORTABLE".into(),
        start: root_start.into(),
        end: "100%".into(),
        role: PartitionRole::Normal,
    });
    actions.push(DiskAction::Format {
        part_path: root_part.clone(),
        fs,
        label: "ARCH_PORTABLE".into(),
    });

    actions.push(DiskAction::Mount {
        source: root_part.clone(),
        target: "/mnt".into(),
        options: Some("noatime".into()),
    });
    if let Some(ep) = &efi_part {
        actions.push(DiskAction::Mount {
            source: ep.clone(),
            target: "/mnt/boot/efi".into(),
            options: None,
        });
    }

    DiskPlan {
        mode: PartitionMode::PortableUsb,
        portable: true,
        target_disks_to_wipe: vec![usb_disk.path.clone()],
        efi_part,
        root_part,
        home_part: None,
        actions,
        impacts,
    }
}

fn append_standard_mounts(
    actions: &mut Vec<DiskAction>,
    root_part: &str,
    efi_part: Option<&str>,
    home_part: Option<&str>,
    is_btrfs: bool,
) {
    if is_btrfs {
        for (subvol, rel_target) in DEFAULT_BTRFS_SUBVOLUMES {
            let target = if *rel_target == "/" {
                "/mnt".to_string()
            } else {
                format!("/mnt{rel_target}")
            };
            actions.push(DiskAction::Mount {
                source: root_part.to_string(),
                target,
                options: Some(format!("noatime,compress=zstd,subvol={subvol}")),
            });
        }
    } else {
        actions.push(DiskAction::Mount {
            source: root_part.to_string(),
            target: "/mnt".into(),
            options: Some("noatime".into()),
        });
    }

    if let Some(efi) = efi_part {
        actions.push(DiskAction::Mount {
            source: efi.to_string(),
            target: "/mnt/boot/efi".into(),
            options: None,
        });
    }

    if let Some(home) = home_part {
        actions.push(DiskAction::Mount {
            source: home.to_string(),
            target: "/mnt/home".into(),
            options: Some("noatime".into()),
        });
    }
}

pub fn parse_size_mib(input: &str) -> Result<u64, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Size cannot be empty".to_string());
    }
    if trimmed.starts_with('-') {
        return Err("Negative sizes are not supported".to_string());
    }

    let s = trimmed.strip_prefix('+').unwrap_or(trimmed).trim_start();
    let split_idx = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());
    let (num_str, unit_raw) = s.split_at(split_idx);
    let unit_trimmed = unit_raw.trim();

    if num_str.is_empty() || num_str == "." {
        return Err(format!("Invalid size '{input}'"));
    }

    let (whole_str, frac_str) = match num_str.split_once('.') {
        Some((w, f)) => {
            if f.is_empty() || f.contains('.') {
                return Err(format!("Invalid decimal number '{num_str}'"));
            }
            (w, f)
        }
        None => (num_str, ""),
    };

    if frac_str.len() > 9 {
        return Err("Too many decimal places (maximum 9)".to_string());
    }

    let whole: u128 = if whole_str.is_empty() {
        0
    } else {
        whole_str
            .parse()
            .map_err(|_| format!("Invalid size '{input}'"))?
    };

    let frac: u128 = if frac_str.is_empty() {
        0
    } else {
        frac_str
            .parse()
            .map_err(|_| format!("Invalid size '{input}'"))?
    };

    let frac_scale: u128 = 10u128.pow(u32::try_from(frac_str.len()).unwrap_or(0));

    let unit_kib: u128 = match unit_trimmed.to_ascii_lowercase().as_str() {
        "k" | "kib" => 1,
        "" | "m" | "mib" => 1024,
        "g" | "gib" => 1024 * 1024,
        "t" | "tib" => 1024 * 1024 * 1024,
        "p" | "pib" => 1024 * 1024 * 1024 * 1024,
        "kb" | "mb" | "gb" | "tb" | "pb" => {
            return Err(format!(
                "Decimal suffix '{unit_trimmed}' is deprecated; use binary suffixes K, M, G, T (or KiB, MiB, GiB, TiB)"
            ));
        }
        _ => {
            return Err(format!(
                "Unknown size suffix '{unit_trimmed}'. Use K, M, G, T (or KiB, MiB, GiB, TiB)"
            ));
        }
    };

    let whole_kib = whole
        .checked_mul(unit_kib)
        .ok_or_else(|| "Size value is too large".to_string())?;
    let frac_kib = frac
        .checked_mul(unit_kib)
        .and_then(|v| v.checked_add(frac_scale / 2))
        .map(|v| v / frac_scale)
        .ok_or_else(|| "Size value is too large".to_string())?;
    let total_kib = whole_kib
        .checked_add(frac_kib)
        .ok_or_else(|| "Size value is too large".to_string())?;

    if total_kib == 0 {
        return Ok(0);
    }
    if total_kib < 1024 {
        return Err("Non-zero size must be at least 1 MiB (1024 KiB)".to_string());
    }

    let mib = total_kib.div_ceil(1024);
    u64::try_from(mib).map_err(|_| "Size value is too large".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_disk(name: &str, path: &str, gib: u64, usb: bool) -> BlockDevice {
        BlockDevice {
            name: name.into(),
            path: path.into(),
            dev_type: "disk".into(),
            size: gib * 1024 * 1024 * 1024,
            fstype: None,
            label: None,
            mountpoint: None,
            model: Some("TestDisk".into()),
            tran: Some(if usb { "usb" } else { "nvme" }.into()),
            rm: usb,
            parttype: None,
            children: vec![],
        }
    }

    #[test]
    fn partition_path_formats_sata_and_nvme() {
        assert_eq!(partition_path("/dev/sda", 1), "/dev/sda1");
        assert_eq!(partition_path("/dev/vda", 2), "/dev/vda2");
        assert_eq!(partition_path("/dev/nvme0n1", 1), "/dev/nvme0n1p1");
        assert_eq!(partition_path("/dev/mmcblk0", 3), "/dev/mmcblk0p3");
    }

    #[test]
    fn single_disk_uefi_creates_efi_btrfs_and_home() {
        let disk = sample_disk("nvme0n1", "/dev/nvme0n1", 256, false);
        let plan = plan_eduhoff_single_disk(
            &disk,
            80 * 1024,
            Some(EfiStrategy::CreateNew {
                disk: disk.path.clone(),
                size_mib: DEFAULT_EFI_SIZE_MIB,
            }),
            None,
        );

        assert_eq!(plan.efi_part.as_deref(), Some("/dev/nvme0n1p1"));
        assert_eq!(plan.root_part, "/dev/nvme0n1p2");
        assert_eq!(plan.home_part.as_deref(), Some("/dev/nvme0n1p3"));
        assert!(plan.actions.iter().any(|a| matches!(
            a,
            DiskAction::CreatePartition {
                role: PartitionRole::Efi,
                ..
            }
        )));
    }

    #[test]
    fn single_disk_bios_uses_bios_grub_and_skips_efi_mount() {
        let disk = sample_disk("vda", "/dev/vda", 64, false);
        let plan = plan_eduhoff_single_disk(&disk, 32 * 1024, None, None);

        assert!(plan.efi_part.is_none());
        assert_eq!(plan.root_part, "/dev/vda2");
        assert_eq!(plan.home_part.as_deref(), Some("/dev/vda3"));
        assert!(plan.actions.iter().any(|a| matches!(
            a,
            DiskAction::CreatePartition {
                role: PartitionRole::BiosBoot,
                ..
            }
        )));
        assert!(!plan.actions.iter().any(|a| matches!(
            a,
            DiskAction::Mount { target, .. } if target == "/mnt/boot/efi"
        )));
    }

    #[test]
    fn dual_disk_preserves_existing_home_and_reuses_efi() {
        let sys_disk = sample_disk("nvme0n1", "/dev/nvme0n1", 256, false);
        let home_disk = sample_disk("nvme1n1", "/dev/nvme1n1", 512, false);
        let plan = plan_eduhoff_dual_disk(
            &sys_disk,
            &home_disk,
            Some(EfiStrategy::ReuseExisting {
                part_path: "/dev/sda1".into(),
            }),
            false,
            Some("/dev/nvme1n1p1"),
        );

        assert_eq!(plan.target_disks_to_wipe, vec!["/dev/nvme0n1"]);
        assert_eq!(plan.efi_part.as_deref(), Some("/dev/sda1"));
        assert_eq!(plan.root_part, "/dev/nvme0n1p1");
        assert_eq!(plan.home_part.as_deref(), Some("/dev/nvme1n1p1"));
        assert!(
            plan.impacts
                .iter()
                .any(|i| i.target == "/dev/nvme1n1p1" && !i.destroyed)
        );
    }

    #[test]
    fn portable_usb_supports_uefi_and_bios() {
        let usb = sample_disk("sdb", "/dev/sdb", 32, true);

        let uefi_plan = plan_portable_usb(&usb, Filesystem::Ext4NoJournal, true);
        assert!(uefi_plan.portable);
        assert_eq!(uefi_plan.efi_part.as_deref(), Some("/dev/sdb1"));
        assert_eq!(uefi_plan.root_part, "/dev/sdb2");

        let bios_plan = plan_portable_usb(&usb, Filesystem::F2fs, false);
        assert!(bios_plan.portable);
        assert!(bios_plan.efi_part.is_none());
        assert_eq!(bios_plan.root_part, "/dev/sdb2");
    }

    #[test]
    fn parses_plain_and_binary_suffixes() {
        assert_eq!(parse_size_mib("0"), Ok(0));
        assert_eq!(parse_size_mib("0G"), Ok(0));
        assert_eq!(parse_size_mib("8192"), Ok(8192));
        assert_eq!(parse_size_mib("8192M"), Ok(8192));
        assert_eq!(parse_size_mib("8192MiB"), Ok(8192));
        assert_eq!(parse_size_mib("100G"), Ok(102_400));
        assert_eq!(parse_size_mib("+100GiB"), Ok(102_400));
        assert_eq!(parse_size_mib("1t"), Ok(1_048_576));
        assert_eq!(parse_size_mib("2048K"), Ok(2));
        assert_eq!(parse_size_mib("1500KiB"), Ok(2));
    }

    #[test]
    fn parses_decimal_binary_sizes() {
        assert_eq!(parse_size_mib("1.5G"), Ok(1536));
        assert_eq!(parse_size_mib("0.5G"), Ok(512));
        assert_eq!(parse_size_mib(".5G"), Ok(512));
        assert_eq!(parse_size_mib("1.5T"), Ok(1_572_864));
    }

    #[test]
    fn rejects_invalid_or_deprecated_sizes() {
        assert!(parse_size_mib("").is_err());
        assert!(parse_size_mib("-10G").is_err());
        assert!(parse_size_mib("512K").is_err());
        assert!(parse_size_mib("100GB").is_err());
        assert!(parse_size_mib("100MB").is_err());
        assert!(parse_size_mib("10.5.2G").is_err());
        assert!(parse_size_mib("100.").is_err());
        assert!(parse_size_mib("abc").is_err());
    }
}
