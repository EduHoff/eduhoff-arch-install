//! Here is the main CLI dialogue for the installer phase 1

use anyhow::Result;

use crate::app::{identity, partition, preflight, selection};
use crate::cli::Cli;
use crate::core::config::InstallConfig;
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

/// the phase 1 installation is orquestrated here
pub fn run_with_cli(cli: &Cli) -> Result<()> {
    theme::print_banner(cli.dry_run);

    let mut cfg = InstallConfig::from_cli(cli);

    loop {
        let items = vec!["Guided Installation (EduHoff Wizard)".to_string()];

        let opts = MenuOptions {
            allow_back: false,
            ..Default::default()
        };

        match prompts::select_menu("Select installation mode:", &items, opts)? {
            MenuOutcome::Selected(0) => break,
            MenuOutcome::Back => unreachable!("Back is not allowed on start menu"),
            MenuOutcome::Exit => {
                theme::print_info("Installation exited by user.");
                return Ok(());
            }
            MenuOutcome::Selected(_) => {}
        }
    }

    let (nav, hw) = preflight::run(cfg.dry_run)?;
    match nav {
        StepNav::Next => {}
        StepNav::Back => return Ok(()),
        StepNav::Exit => {
            theme::print_info("Installation exited by user.");
            return Ok(());
        }
    }

    let mut stage = 0u8;
    while stage < 3 {
        let step_res = match stage {
            0 => identity::run(&mut cfg, &hw)?,
            1 => partition::run(&mut cfg, hw.is_uefi)?,
            2 => selection::run(&mut cfg)?,
            _ => StepNav::Next,
        };

        match step_res {
            StepNav::Next => stage += 1,
            StepNav::Back => {
                if stage == 0 {
                    theme::print_info("Installation canceled by user.");
                    return Ok(());
                }
                stage -= 1;
            }
            StepNav::Exit => {
                theme::print_info("Installation exited by user.");
                return Ok(());
            }
        }
    }

    theme::print_section(
        "6 / 6",
        "Install Base System (pacstrap + chroot + Phase 2 staging)",
    );
    summary::print_install_summary(&cfg);

    if !prompts::confirm("Start base Arch Linux installation now?", true)? {
        theme::print_info("Installation aborted before pacstrap.");
        return Ok(());
    }

    runner::run_pacstrap(&cfg, &hw)?;
    theme::print_ok("pacstrap completed.");

    runner::run_chroot_setup(&cfg, hw.is_uefi)?;
    theme::print_ok("chroot configuration completed.");

    runner::stage_phase2(&cfg)?;
    theme::print_ok("Phase 2 post-install bundle staged in user's home.");

    println!();
    theme::print_ok("Base installation finished!");
    theme::print_info(
        "After rebooting and logging in as your new user, Phase 2 will start automatically.",
    );

    if !cfg.dry_run && prompts::confirm("Reboot into your new Arch Linux system now?", false)? {
        if let Err(err) = exe::run_checked("umount", &["-R", &cfg.target_mount.to_string_lossy()]) {
            theme::print_warn(&format!(
                "Failed to unmount {} cleanly ({err}); rebooting anyway.",
                cfg.target_mount.display()
            ));
        }
        exe::run_checked("reboot", &[])?;
    }

    Ok(())
}
