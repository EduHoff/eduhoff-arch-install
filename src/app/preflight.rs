//! Check for network and hardware requiriments to ensure the rest of the program flow can continue or not

use anyhow::{Result, bail};

use crate::app::wizard::StepNav;
use crate::core::hardware::{HardwareReport, PreflightStatus};
use crate::sys::{exe, probe};
use crate::ui::prompts::{self, MenuOptions, MenuOutcome};
use crate::ui::{summary, theme};

/// The function that runs the main logic of the preflight section
pub fn run(dry_run: bool) -> Result<(StepNav, HardwareReport)> {
    theme::print_section("1-2 / 6", "Network & Hardware Preflight");

    if ensure_network(dry_run)? == StepNav::Exit {
        return Ok((StepNav::Exit, probe::probe_hardware()?));
    }

    if probe::check_internet() {
        if dry_run {
            theme::print_dry_run("Skipped enabling NTP (timedatectl set-ntp true).");
        } else if let Err(err) = probe::enable_ntp() {
            theme::print_warn(&format!("Could not enable NTP ({err}); continuing."));
        }
    }

    loop {
        let hw = probe::probe_hardware()?;
        summary::print_hardware_report(&hw);
        println!();

        match hw.evaluate() {
            PreflightStatus::Ok => {
                theme::print_ok("Hardware meets all Arch Linux installation requirements.");
                return Ok((StepNav::Next, hw));
            }

            PreflightStatus::Warnings(warnings) => {
                for w in &warnings {
                    theme::print_warn(w);
                }
                println!();

                let options = vec![
                    "Continue guided installation anyway".to_string(),
                    "Re-check hardware & network".to_string(),
                ];
                match prompts::select_menu(
                    "Warnings detected. How do you want to proceed?",
                    &options,
                    MenuOptions::default(),
                )? {
                    MenuOutcome::Selected(0) => return Ok((StepNav::Next, hw)),
                    MenuOutcome::Back => return Ok((StepNav::Back, hw)),
                    MenuOutcome::Exit => return Ok((StepNav::Exit, hw)),
                    MenuOutcome::Selected(_) => {}
                }
            }

            PreflightStatus::Blocked(blockers) => {
                for b in &blockers {
                    theme::print_error(b);
                }
                println!();

                if dry_run
                    && prompts::confirm("[DRY-RUN] Bypass hardware blockers for testing?", false)?
                {
                    return Ok((StepNav::Next, hw));
                }

                let options = vec![
                    "Re-check hardware".to_string(),
                    "Abort installer".to_string(),
                ];
                match prompts::select_menu(
                    "Guided installation is blocked due to hardware requirements:",
                    &options,
                    MenuOptions::default(),
                )? {
                    MenuOutcome::Selected(1) => {
                        bail!("Aborted due to unmet hardware prerequisites.")
                    }
                    MenuOutcome::Back => return Ok((StepNav::Back, hw)),
                    MenuOutcome::Exit => return Ok((StepNav::Exit, hw)),
                    MenuOutcome::Selected(_) => {}
                }
            }
        }
    }
}

fn ensure_network(dry_run: bool) -> Result<StepNav> {
    loop {
        if probe::check_internet() {
            theme::print_ok("Internet connection verified.");
            return Ok(StepNav::Next);
        }

        theme::print_warn("No internet connection detected.");
        let mut options = vec!["Retry connection check".to_string()];
        let has_iwctl = exe::command_exists("iwctl");
        let has_nmtui = exe::command_exists("nmtui");

        if has_iwctl {
            options.push("Configure Wi-Fi with iwctl".to_string());
        }
        if has_nmtui {
            options.push("Configure network with nmtui".to_string());
        }
        options.push("Continue offline (not recommended)".to_string());

        let opts = MenuOptions {
            allow_back: false,
            ..Default::default()
        };

        match prompts::select_menu("Network is required for pacstrap:", &options, opts)? {
            MenuOutcome::Back => unreachable!("Back is not allowed"),
            MenuOutcome::Exit => return Ok(StepNav::Exit),
            MenuOutcome::Selected(idx) => {
                let Some(chosen) = options.get(idx) else {
                    continue;
                };
                if chosen.starts_with("Retry") {
                } else if chosen.contains("iwctl") {
                    if dry_run {
                        theme::print_dry_run("Would launch iwctl.");
                    } else if let Err(err) = exe::run_checked("iwctl", &[]) {
                        theme::print_warn(&format!("iwctl exited with an error: {err}"));
                    }
                } else if chosen.contains("nmtui") {
                    if dry_run {
                        theme::print_dry_run("Would launch nmtui.");
                    } else if let Err(err) = exe::run_checked("nmtui", &[]) {
                        theme::print_warn(&format!("nmtui exited with an error: {err}"));
                    }
                } else {
                    theme::print_warn("Proceeding without internet verification.");
                    return Ok(StepNav::Next);
                }
            }
        }
    }
}
