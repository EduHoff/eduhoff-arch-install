use std::fs;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result};
use sysinfo::System;

use crate::core::hardware::{CpuVendor, GpuVendor, HardwareReport};
use crate::core::storage::{BlockDevice, LsblkOutput};
use crate::sys::exe::{run_checked, run_output};

const BYTES_TO_MIB: u64 = 1_048_576;

pub fn probe_hardware() -> Result<HardwareReport> {
    let arch = std::env::consts::ARCH.to_string();
    let ram_mib = detect_total_ram_mib()?;
    let (is_uefi, uefi_bits) = detect_uefi();
    let cpu_vendor = detect_cpu_vendor();
    let gpu_vendor = detect_gpu_vendor();
    let has_internet = check_internet();
    let disk_count =
        list_block_devices().map_or(0, |devs| devs.iter().filter(|d| d.is_disk()).count());

    Ok(HardwareReport {
        arch,
        ram_mib,
        is_uefi,
        uefi_bits,
        cpu_vendor,
        gpu_vendor,
        has_internet,
        disk_count,
    })
}

pub fn detect_total_ram_mib() -> Result<u64> {
    let mut sys = System::new().context("Failed to initialize sysinfo")?;
    sys.refresh_memory();
    Ok(sys.total_memory() / BYTES_TO_MIB)
}

#[must_use]
pub fn detect_uefi() -> (bool, Option<u8>) {
    let efi_dir = Path::new("/sys/firmware/efi");
    if !efi_dir.is_dir() {
        return (false, None);
    }

    let bits = fs::read_to_string(efi_dir.join("fw_platform_size"))
        .ok()
        .and_then(|s| s.trim().parse::<u8>().ok());

    (true, bits)
}

#[must_use]
pub fn detect_cpu_vendor() -> CpuVendor {
    let Ok(cpuinfo) = fs::read_to_string("/proc/cpuinfo") else {
        return CpuVendor::Unknown;
    };
    let lower = cpuinfo.to_ascii_lowercase();
    if lower.contains("authenticamd") {
        CpuVendor::Amd
    } else if lower.contains("genuineintel") {
        CpuVendor::Intel
    } else {
        CpuVendor::Unknown
    }
}

#[must_use]
pub fn detect_gpu_vendor() -> GpuVendor {
    let Ok(lspci) = run_output("lspci", &["-nn"]) else {
        return GpuVendor::Unknown;
    };

    let gpu_lines: String = lspci
        .lines()
        .filter(|line| {
            let l = line.to_ascii_lowercase();
            l.contains("vga") || l.contains("3d") || l.contains("display")
        })
        .collect::<Vec<_>>()
        .join("\n")
        .to_ascii_lowercase();

    if gpu_lines.contains("amd") || gpu_lines.contains("ati") || gpu_lines.contains("radeon") {
        GpuVendor::Amd
    } else if gpu_lines.contains("intel") {
        GpuVendor::Intel
    } else if gpu_lines.contains("nvidia") {
        GpuVendor::Nvidia
    } else {
        GpuVendor::Unknown
    }
}

/// I suppose I will write what this functions does here
///
/// # Panics
///
/// Will panic if... I also don't know
#[must_use]
pub fn check_internet() -> bool {
    let timeout = Duration::from_secs(3);

    if let Ok(addrs) = "archlinux.org:443".to_socket_addrs() {
        for addr in addrs {
            if TcpStream::connect_timeout(&addr, timeout).is_ok() {
                return true;
            }
        }
    }

    let fallback: SocketAddr = "1.1.1.1:443".parse().expect("valid static socket addr");
    TcpStream::connect_timeout(&fallback, timeout).is_ok()
}

pub fn list_block_devices() -> Result<Vec<BlockDevice>> {
    let raw = run_output(
        "lsblk",
        &[
            "-J",
            "-b",
            "-o",
            "NAME,PATH,SIZE,TYPE,FSTYPE,LABEL,PARTTYPE,MOUNTPOINT,MODEL,RM,TRAN",
        ],
    )
    .context("Failed to execute lsblk")?;

    let parsed: LsblkOutput =
        serde_json::from_str(&raw).context("Failed to parse lsblk JSON output")?;

    Ok(parsed.blockdevices)
}

pub fn load_keymap(keymap: &str) -> Result<()> {
    run_checked("loadkeys", &[keymap])
}

pub fn enable_ntp() -> Result<()> {
    run_checked("timedatectl", &["set-ntp", "true"])
}

pub fn mount_read_only(part_path: &str, mountpoint: &Path) -> Result<()> {
    fs::create_dir_all(mountpoint).with_context(|| {
        format!(
            "Failed to create inspect mountpoint {}",
            mountpoint.display()
        )
    })?;
    run_checked(
        "mount",
        &["-o", "ro", part_path, &mountpoint.to_string_lossy()],
    )
}

pub fn unmount_path(mountpoint: &Path) -> Result<()> {
    if !mountpoint.exists() {
        return Ok(());
    }

    let is_mounted = Command::new("mountpoint")
        .arg("-q")
        .arg(mountpoint)
        .status()
        .context("Failed to check mountpoint status")?
        .success();

    if is_mounted {
        run_checked("umount", &[&mountpoint.to_string_lossy()])?;
    }

    Ok(())
}
