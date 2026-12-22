//! Here is the main CLI dialogue for the installer phase 1

use anyhow::Result;

use crate::app::{identity, partition, preflight, selection};
use crate::cli::Cli;
use crate::core::config::InstallConfig;
use crate::core::hardware::HardwareReport;
use crate::sys::{exe, runner};
use crate::ui::prompts::{MenuOptions, MenuOutcome};
use crate::ui::{prompts, summary, theme};

/// Actions possible to the flow of the wizard
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepNav {
    Next,
    Back,
    Exit,
}

// State Machine of phase 1 installer
enum Stage {
    StartMenu,
    Preflight,
    Identity(HardwareReport),
    Partition(HardwareReport),
    Selection(HardwareReport),
}

/// the phase 1 installation is orquestrated here
pub fn run_with_cli(cli: &Cli) -> Result<()> {
    theme::print_banner(cli.dry_run);

    let mut cfg = InstallConfig::from_cli(cli);
    let mut stage = Stage::StartMenu;

    let wizard_result = loop {
        stage = match stage {
            Stage::StartMenu => match run_start_menu(cfg.dry_run)? {
                StepNav::Next => Stage::Preflight,
                StepNav::Back => unreachable!("Back is not allowed on start menu"),
                StepNav::Exit => break None,
            },
            Stage::Preflight => {
                let (nav, hw) = preflight::run(cfg.dry_run)?;
                match nav {
                    StepNav::Next => Stage::Identity(hw),
                    StepNav::Back => Stage::StartMenu,
                    StepNav::Exit => break None,
                }
            }
            Stage::Identity(hw) => match identity::run(&mut cfg, &hw)? {
                StepNav::Next => Stage::Partition(hw),
                StepNav::Back => Stage::StartMenu,
                StepNav::Exit => break None,
            },
            Stage::Partition(hw) => match partition::run(&mut cfg, hw.is_uefi)? {
                StepNav::Next => Stage::Selection(hw),
                StepNav::Back => Stage::Identity(hw),
                StepNav::Exit => break None,
            },
            Stage::Selection(hw) => match selection::run(&mut cfg)? {
                StepNav::Next => break Some(hw),
                StepNav::Back => Stage::Partition(hw),
                StepNav::Exit => break None,
            },
        };
    };

    let Some(hw) = wizard_result else {
        if cfg.dry_run {
            theme::print_dry_run("Simulation exited by user.");
        } else {
            theme::print_info("Installation exited by user.");
        }
        return Ok(());
    };

    theme::print_section(
        "6 / 6",
        "Install Base System (pacstrap + chroot + Phase 2 staging)",
    );

    summary::print_install_summary(&cfg);

    if cfg.dry_run {
        theme::print_dry_run(
            "Simulation mode active: pacstrap, chroot, and staging commands will only be printed.",
        );
    }

    let confirm_prompt = if cfg.dry_run {
        "[DRY-RUN] Simulate base Arch Linux installation now?"
    } else {
        "Start base Arch Linux installation now?"
    };
    if !prompts::confirm(confirm_prompt, true)? {
        if cfg.dry_run {
            theme::print_dry_run("Simulation aborted before pacstrap.");
        } else {
            theme::print_info("Installation aborted before pacstrap.");
        }
        return Ok(());
    }

    runner::run_pacstrap(&cfg, &hw)?;
    if cfg.dry_run {
        theme::print_dry_run("pacstrap simulated.");
    } else {
        theme::print_ok("pacstrap completed.");
    }

    runner::run_chroot_setup(&cfg, hw.is_uefi)?;
    if cfg.dry_run {
        theme::print_dry_run("chroot configuration simulated.");
    } else {
        theme::print_ok("chroot configuration completed.");
    }

    runner::stage_phase2(&cfg)?;
    if cfg.dry_run {
        theme::print_dry_run("Phase 2 post-install bundle staging simulated.");
    } else {
        theme::print_ok("Phase 2 post-install bundle staged in user's home.");
    }

    println!();
    if cfg.dry_run {
        theme::print_dry_run("Base installation simulation finished. No system changes were made.");
        theme::print_dry_run(
            "Reboot skipped in simulation mode. Re-run without --dry-run to install for real.",
        );
    } else {
        theme::print_ok("Base installation finished!");
        theme::print_info(
            "After rebooting and logging in as your new user, Phase 2 will start automatically.",
        );

        if prompts::confirm("Reboot into your new Arch Linux system now?", false)? {
            if let Err(err) =
                exe::run_checked("umount", &["-R", &cfg.target_mount.to_string_lossy()])
            {
                theme::print_warn(&format!(
                    "Failed to unmount {} cleanly ({err}); rebooting anyway.",
                    cfg.target_mount.display()
                ));
            }
            exe::run_checked("reboot", &[])?;
        }
    }

    Ok(())
}

fn run_start_menu(dry_run: bool) -> Result<StepNav> {
    let items = vec!["Guided Installation (EduHoff Wizard)".to_string()];
    let opts = MenuOptions {
        allow_back: false,
        ..Default::default()
    };
    let prompt = if dry_run {
        "[DRY-RUN] Select installation mode:"
    } else {
        "Select installation mode:"
    };

    loop {
        match prompts::select_menu(prompt, &items, opts)? {
            MenuOutcome::Selected(0) => return Ok(StepNav::Next),
            MenuOutcome::Back => unreachable!("Back is not allowed on start menu"),
            MenuOutcome::Exit => return Ok(StepNav::Exit),
            MenuOutcome::Selected(_) => {}
        }
    }
}
