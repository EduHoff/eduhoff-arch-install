//! Here is the color of the mensagens are decided

use dialoguer::theme::ColorfulTheme;

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const RED: &str = "\x1b[31m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const CYAN: &str = "\x1b[36m";
const MAGENTA: &str = "\x1b[35m";

#[must_use]
pub fn theme() -> ColorfulTheme {
    ColorfulTheme::default()
}

pub fn print_banner(dry_run: bool) {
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

/// Mostra a sessão o título da sessão atual e o número da etapa
pub fn print_section(step: &str, title: &str) {
    println!();
    println!("{BOLD}{CYAN}==> [{step}] {title}{RESET}");
    println!("{CYAN}------------------------------------------------------------{RESET}");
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
