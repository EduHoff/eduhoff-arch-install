use std::process::ExitCode;

use eduhoff_arch_install::app::{post_install, wizard};
use eduhoff_arch_install::core::config::CliOptions;
use eduhoff_arch_install::ui::theme::print_error;

fn main() -> ExitCode {
    let cli = match CliOptions::from_env() {
        Ok(opts) => opts,
        Err(msg) => {
            if msg.starts_with("Usage:") {
                println!("{msg}");
                return ExitCode::SUCCESS;
            }
            eprintln!("{msg}");
            return ExitCode::FAILURE;
        }
    };

    let result = if cli.post_install {
        post_install::run(&cli)
    } else {
        wizard::run(&cli)
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            print_error(&format!("{err:#}"));
            ExitCode::FAILURE
        }
    }
}
