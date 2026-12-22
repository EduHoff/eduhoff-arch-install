//! Here is the color of the mensagens are decided

use std::sync::atomic::{AtomicBool, Ordering};

use dialoguer::theme::ColorfulTheme;

static DRY_RUN: AtomicBool = AtomicBool::new(false);

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const RED: &str = "\x1b[31m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const CYAN: &str = "\x1b[36m";
const MAGENTA: &str = "\x1b[35m";

pub fn set_dry_run(enabled: bool) {
    DRY_RUN.store(enabled, Ordering::Relaxed);
}

#[must_use]
pub fn is_dry_run() -> bool {
    DRY_RUN.load(Ordering::Relaxed)
}

#[must_use]
pub fn theme() -> ColorfulTheme {
    ColorfulTheme::default()
}

pub fn print_banner(dry_run: bool) {
    set_dry_run(dry_run);
    println!();
    println!("{BOLD}{CYAN}============================================================{RESET}");
    println!("{BOLD}{CYAN}                 EDUHOFF ARCH LINUX INSTALLER               {RESET}");
    println!("{BOLD}{CYAN}============================================================{RESET}");
    if dry_run {
        println!(
            "{BOLD}{MAGENTA}  [DRY-RUN MODE] No disks will be modified or scripts run.  {RESET}"
        );
    }
    println!();
}

/// The session displays the title of the current session and the step number.
pub fn print_section(step: &str, title: &str) {
    let tag = if is_dry_run() {
        format!(" {BOLD}{MAGENTA}[DRY-RUN]{RESET}")
    } else {
        String::new()
    };
    println!();
    println!("{BOLD}{CYAN}==> [{step}] {title}{RESET}{tag}");
    println!("{CYAN}------------------------------------------------------------{RESET}");
}

#[must_use]
pub fn format_dry_run(msg: &str) -> String {
    format!("{BOLD}{MAGENTA}[DRY-RUN]{RESET} {msg}")
}

pub fn print_dry_run(msg: &str) {
    println!("{BOLD}{MAGENTA}[DRY-RUN]{RESET} {msg}");
}

pub fn print_info(msg: &str) {
    println!("{CYAN}[INFO]{RESET} {msg}");
}

pub fn print_ok(msg: &str) {
    println!("{GREEN}[OK]{RESET} {msg}");
}

pub fn print_warn(msg: &str) {
    println!("{YELLOW}[WARN]{RESET} {msg}");
}

pub fn print_error(msg: &str) {
    eprintln!("{BOLD}{RED}[ERROR]{RESET} {msg}");
}

pub fn print_danger_box(lines: &[&str]) {
    println!();
    println!("{BOLD}{RED}!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!{RESET}");
    for line in lines {
        println!("{BOLD}{RED}  {line}{RESET}");
    }
    println!("{BOLD}{RED}!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!{RESET}");
    println!();
}
