use anyhow::{Result, bail};

use crate::app::wizard::StepNav;
use crate::core::hardware::{HardwareReport, PreflightStatus};
use crate::sys::exe::{command_exists, open_manual_shell, run_checked};
use crate::sys::probe::{check_internet, enable_ntp, probe_hardware};
use crate::ui::prompts::{MenuOutcome, confirm, select_menu};
use crate::ui::summary::print_hardware_report;
use crate::ui::theme::{print_error, print_info, print_ok, print_section, print_warn};

pub fn run(dry_run: bool) -> Result<(StepNav, HardwareReport)> {
    print_section("1-2 / 6", "Network & Hardware Preflight");

    ensure_network(dry_run)?;

    if !dry_run && check_internet() {
        let _ = enable_ntp();
    }

    loop {
        let hw = probe_hardware()?;
        print_hardware_report(&hw);
        println!();

        match hw.evaluate() {
            PreflightStatus::Ok => {
                print_ok("Hardware meets all Arch Linux installation requirements.");
                return Ok((StepNav::Next, hw));
            }
            PreflightStatus::Warnings(warnings) => {
                for w in &warnings {
                    print_warn(w);
                }
                println!();

                let options = vec![
                    "Continue guided installation anyway".to_string(),
                    "Re-check hardware & network".to_string(),
                ];
                match select_menu(
                    "Warnings detected. How do you want to proceed?",
                    &options,
                    0,
                    true,
                )? {
                    MenuOutcome::Selected(0) => return Ok((StepNav::Next, hw)),
                    MenuOutcome::Selected(1) => continue,
                    MenuOutcome::ManualShell => {
                        open_manual_shell(None)?;
                        continue;
                    }
                    MenuOutcome::Back => return Ok((StepNav::Back, hw)),
                    MenuOutcome::Selected(_) => continue,
                }
            }
            PreflightStatus::Blocked(blockers) => {
                for b in &blockers {
                    print_error(b);
                }
                println!();

                if dry_run
                    && confirm(
                        "Dry-run active: bypass hardware blockers for testing?",
                        false,
                    )?
                {
                    return Ok((StepNav::Next, hw));
                }

                let options = vec![
                    "Re-check hardware".to_string(),
                    "Abort installer".to_string(),
                ];
                match select_menu(
                    "Guided installation is blocked due to hardware requirements:",
                    &options,
                    0,
                    true,
                )? {
                    MenuOutcome::Selected(0) => continue,
                    MenuOutcome::Selected(1) => {
                        bail!("Aborted due to unmet hardware prerequisites.")
                    }
                    MenuOutcome::ManualShell => {
                        open_manual_shell(None)?;
                        continue;
                    }
                    MenuOutcome::Back => return Ok((StepNav::Back, hw)),
                    MenuOutcome::Selected(_) => continue,
                }
            }
        }
    }
}

fn ensure_network(dry_run: bool) -> Result<()> {
    loop {
        if check_internet() {
            print_ok("Internet connection verified.");
            return Ok(());
        }

        print_warn("No internet connection detected.");
        let mut options = vec!["Retry connection check".to_string()];
        let has_iwctl = command_exists("iwctl");
        let has_nmtui = command_exists("nmtui");

        if has_iwctl {
            options.push("Configure Wi-Fi with iwctl".to_string());
        }
        if has_nmtui {
            options.push("Configure network with nmtui".to_string());
        }
        options.push("Continue offline (not recommended)".to_string());

        match select_menu("Network is required for pacstrap:", &options, 0, false)? {
            MenuOutcome::ManualShell => open_manual_shell(None)?,
            MenuOutcome::Back => continue,
            MenuOutcome::Selected(idx) => {
                let chosen = &options[idx];
                if chosen.starts_with("Retry") {
                    continue;
                } else if chosen.contains("iwctl") {
                    if dry_run {
                        print_info("[DRY-RUN] Would launch iwctl.");
                    } else {
                        let _ = run_checked("iwctl", &[]);
                    }
                } else if chosen.contains("nmtui") {
                    if dry_run {
                        print_info("[DRY-RUN] Would launch nmtui.");
                    } else {
                        let _ = run_checked("nmtui", &[]);
                    }
                } else {
                    print_warn("Proceeding without internet verification.");
                    return Ok(());
                }
            }
        }
    }
}
