use std::fmt;

pub const MIN_HARD_RAM_MIB: u64 = 1024;
pub const RECOMMENDED_RAM_MIB: u64 = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuVendor {
    Amd,
    Intel,
    Unknown,
}

impl CpuVendor {
    #[must_use]
    pub fn as_pacstrap_arg(self) -> &'static str {
        match self {
            Self::Amd => "amd",
            Self::Intel => "intel",
            Self::Unknown => "all",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuVendor {
    Amd,
    Intel,
    Nvidia,
    Unknown,
}

impl GpuVendor {
    #[must_use]
    pub fn as_pacstrap_arg(self) -> &'static str {
        match self {
            Self::Amd => "amd",
            Self::Intel => "intel",
            Self::Nvidia => "nvidia",
            Self::Unknown => "all",
        }
    }
}

#[derive(Debug, Clone)]
pub struct HardwareReport {
    pub arch: String,
    pub ram_mib: u64,
    pub is_uefi: bool,
    pub uefi_bits: Option<u8>,
    pub cpu_vendor: CpuVendor,
    pub gpu_vendor: GpuVendor,
    pub has_internet: bool,
    pub disk_count: usize,
}

/// It stores informations relevant for the Preflight diagnostic on the Hardware
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreflightStatus {
    Ok,
    Warnings(Vec<String>),
    Blocked(Vec<String>),
}

/// Swap size based on Red Hat recommendations
#[must_use]
pub fn recommended_swap_mib(ram_mib: u64, hibernation: bool) -> u64 {
    if ram_mib < 2048 {
        if hibernation {
            ram_mib * 3
        } else {
            ram_mib * 2
        }
    } else if (2048..8192).contains(&ram_mib) {
        if hibernation { ram_mib * 2 } else { ram_mib }
    } else if (8192..65536).contains(&ram_mib) {
        if hibernation {
            ram_mib + (ram_mib / 2)
        } else {
            8192
        }
    } else {
        4096
    }
}

impl HardwareReport {
    /// This function evalute if exist any warnings or blocks on the system to the preflight be cable of display
    #[must_use]
    pub fn evaluate(&self) -> PreflightStatus {
        let mut blockers = Vec::new();
        let mut warnings = Vec::new();

        if self.arch != "x86_64" {
            blockers.push(format!(
                "Unsupported architecture '{}' (Arch Linux requires x86_64).",
                self.arch
            ));
        }

        if self.ram_mib < MIN_HARD_RAM_MIB {
            blockers.push(format!(
                "Insufficient RAM: {} MiB detected (minimum required for live ISO: {} MiB).",
                self.ram_mib, MIN_HARD_RAM_MIB
            ));
        } else if self.ram_mib < RECOMMENDED_RAM_MIB {
            warnings.push(format!(
                "Low RAM: {} MiB detected (recommended: >= {} MiB).",
                self.ram_mib, RECOMMENDED_RAM_MIB
            ));
        }

        if self.disk_count == 0 {
            blockers.push("No available disks detected via lsblk.".to_string());
        }

        if !self.is_uefi {
            warnings.push(
                "System booted in BIOS/Legacy mode. Installer will use GPT + 2 MiB BIOS Boot partition (i386-pc GRUB)."
                    .to_string(),
            );
        } else if self.uefi_bits == Some(32) {
            warnings.push("32-bit UEFI firmware detected (64-bit expected).".to_string());
        }

        if !self.has_internet {
            warnings.push("No internet connection detected.".to_string());
        }

        if !blockers.is_empty() {
            PreflightStatus::Blocked(blockers)
        } else if !warnings.is_empty() {
            PreflightStatus::Warnings(warnings)
        } else {
            PreflightStatus::Ok
        }
    }
}

impl fmt::Display for HardwareReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let firmware = if self.is_uefi {
            format!("UEFI ({}-bit)", self.uefi_bits.unwrap_or(64))
        } else {
            "BIOS/Legacy".to_string()
        };
        let net = if self.has_internet {
            "Online"
        } else {
            "Offline"
        };

        write!(
            f,
            "Arch: {} | RAM: {} MiB | Firmware: {} | CPU: {:?} | GPU: {:?} | Disks: {} | Network: {}",
            self.arch,
            self.ram_mib,
            firmware,
            self.cpu_vendor,
            self.gpu_vendor,
            self.disk_count,
            net
        )
    }
}

#[allow(clippy::panic, reason = "panic is allowed in test modules")]
#[cfg(test)]
mod tests {
    use super::*;

    fn base_report() -> HardwareReport {
        HardwareReport {
            arch: "x86_64".into(),
            ram_mib: 8192,
            is_uefi: true,
            uefi_bits: Some(64),
            cpu_vendor: CpuVendor::Amd,
            gpu_vendor: GpuVendor::Amd,
            has_internet: true,
            disk_count: 2,
        }
    }

    #[test]
    fn passes_on_valid_hardware() {
        assert_eq!(base_report().evaluate(), PreflightStatus::Ok);
    }

    #[test]
    fn blocks_low_ram_or_wrong_arch() {
        let mut r = base_report();
        r.ram_mib = 512;
        assert!(matches!(r.evaluate(), PreflightStatus::Blocked(_)));

        let mut r2 = base_report();
        r2.arch = "aarch64".into();
        assert!(matches!(r2.evaluate(), PreflightStatus::Blocked(_)));
    }

    #[test]
    fn warns_on_bios_and_1536mb_ram() {
        let mut r = base_report();
        r.ram_mib = 1536;
        r.is_uefi = false;
        match r.evaluate() {
            PreflightStatus::Warnings(w) => assert_eq!(w.len(), 2),
            other => panic!("Expected Warnings, got {other:?}"),
        }
    }

    #[test]
    fn calculates_redhat_swap_recommendations() {
        assert_eq!(recommended_swap_mib(1024, false), 2048);
        assert_eq!(recommended_swap_mib(1024, true), 3072);
        assert_eq!(recommended_swap_mib(4096, false), 4096);
        assert_eq!(recommended_swap_mib(4096, true), 8192);
        assert_eq!(recommended_swap_mib(16384, false), 8192);
        assert_eq!(recommended_swap_mib(16384, true), 24576);
        assert_eq!(recommended_swap_mib(65536, false), 4096);
    }
}
