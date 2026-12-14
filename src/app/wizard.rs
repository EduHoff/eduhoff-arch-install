use anyhow::Result;

use crate::app::{identity, partition, preflight, selection};
use crate::cli::Cli;
use crate::core::config::InstallConfig;
use crate::sys::exe::{open_manual_shell, run_checked};
use crate::sys::runner::{run_chroot_setup, run_pacstrap, stage_phase2};
use crate::ui::prompts::{MenuOutcome, confirm, select_menu};
use crate::ui::summary::print_install_summary;
use crate::ui::theme::{print_banner, print_info, print_ok, print_section, print_warn};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepNav {
    Next,
    Back,
}

pub fn run_with_cli(cli: &Cli) -> Result<()> {
    print_banner(cli.dry_run);

    let mut cfg = InstallConfig::from_cli(cli);

    loop {
        let items = vec![
            "Guided Installation (EduHoff Wizard)".to_string(),
            "Manual Installation (drop into Bash shell)".to_string(),
            "Exit".to_string(),
        ];

        match select_menu("Select installation mode:", &items, 0, false)? {
            MenuOutcome::Selected(0) => break,
            MenuOutcome::Selected(1) | MenuOutcome::ManualShell => {
                open_manual_shell(None)?;
                if !confirm("Return to the installer menu?", true)? {
                    return Ok(());
                }
            }
            MenuOutcome::Selected(2) | MenuOutcome::Back => {
                print_info("Exiting installer.");
                return Ok(());
            }
            MenuOutcome::Selected(_) => {}
        }
    }

    let (nav, hw) = preflight::run(cfg.dry_run)?;
    if nav == StepNav::Back {
        return Ok(());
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
                    print_info("Installation canceled by user.");
                    return Ok(());
                }
                stage -= 1;
            }
        }
    }

    print_section(
        "6 / 6",
        "Install Base System (pacstrap + chroot + Phase 2 staging)",
    );
    print_install_summary(&cfg);

    if !confirm("Start base Arch Linux installation now?", true)? {
        print_info("Installation aborted before pacstrap.");
        return Ok(());
    }

    run_pacstrap(&cfg, &hw)?;
    print_ok("pacstrap completed.");

    run_chroot_setup(&cfg, hw.is_uefi)?;
    print_ok("chroot configuration completed.");

    stage_phase2(&cfg)?;
    print_ok("Phase 2 post-install bundle staged in user's home.");

    println!();
    print_ok("Base installation finished!");
    print_info(
        "After rebooting and logging in as your new user, Phase 2 will start automatically.",
    );

    if !cfg.dry_run && confirm("Reboot into your new Arch Linux system now?", false)? {
        if let Err(err) = run_checked("umount", &["-R", &cfg.target_mount.to_string_lossy()]) {
            print_warn(&format!(
                "Failed to unmount {} cleanly ({err}); rebooting anyway.",
                cfg.target_mount.display()
            ));
        }
        run_checked("reboot", &[])?;
    }

    Ok(())
}
