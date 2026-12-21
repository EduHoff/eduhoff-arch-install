//! Auxiliar functions using `dialoguer` to the user interact with the Program

use std::path::Path;

use anyhow::{Context, Result};
use dialoguer::{Confirm, Input, MultiSelect, Password, Select};

use crate::{core::storage, sys::exe, ui::theme};

/// Possible menu options
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuOutcome {
    Selected(usize),
    Back,
    Exit,
}

/// Struct to config what will be displayed in the menu
#[derive(Debug, Clone, Copy)]
pub struct MenuOptions<'a> {
    pub default: usize,
    pub allow_back: bool,
    pub allow_shell: bool,
    pub allow_exit: bool,
    pub shell_cwd: Option<&'a Path>,
}

/// Default values for `MenuOptions`
impl Default for MenuOptions<'_> {
    fn default() -> Self {
        Self {
            default: 0,
            allow_back: true,
            allow_shell: true,
            allow_exit: true,
            shell_cwd: None,
        }
    }
}

/// Allow the user to choosen between default and specific
pub fn select_menu(
    prompt: &str,
    items: &[String],
    options: MenuOptions<'_>,
) -> Result<MenuOutcome> {
    let mut display_items = items.to_vec();

    let shell_idx = options.allow_shell.then(|| {
        let idx = display_items.len();
        display_items.push("[Open manual shell]".to_string());
        idx
    });

    let back_idx = options.allow_back.then(|| {
        let idx = display_items.len();
        display_items.push("[Back]".to_string());
        idx
    });

    let exit_idx = options.allow_exit.then(|| {
        let idx = display_items.len();
        display_items.push("[Exit]".to_string());
        idx
    });

    let safe_default = options.default.min(display_items.len().saturating_sub(1));

    loop {
        let chosen = Select::with_theme(&theme::theme())
            .with_prompt(prompt)
            .items(&display_items)
            .default(safe_default)
            .interact()
            .context("Failed to read menu selection")?;

        if shell_idx == Some(chosen) {
            exe::open_manual_shell(options.shell_cwd)?;
        } else if back_idx == Some(chosen) {
            return Ok(MenuOutcome::Back);
        } else if exit_idx == Some(chosen) {
            if confirm("Are you sure you would like to exit?", false)? {
                return Ok(MenuOutcome::Exit);
            }
        } else {
            return Ok(MenuOutcome::Selected(chosen));
        }
    }
}

pub fn select_simple(prompt: &str, items: &[String], default: usize) -> Result<usize> {
    let safe_default = default.min(items.len().saturating_sub(1));
    Select::with_theme(&theme::theme())
        .with_prompt(prompt)
        .items(items)
        .default(safe_default)
        .interact()
        .context("Failed to read selection")
}

pub fn multi_select(prompt: &str, items: &[String], defaults: &[bool]) -> Result<Vec<usize>> {
    MultiSelect::with_theme(&theme::theme())
        .with_prompt(prompt)
        .items(items)
        .defaults(defaults)
        .interact()
        .context("Failed to read multi-selection")
}

/// Allow the user to confirm or deny an action
pub fn confirm(prompt: &str, default: bool) -> Result<bool> {
    Confirm::with_theme(&theme::theme())
        .with_prompt(prompt)
        .default(default)
        .interact()
        .context("Failed to read confirmation")
}

/// Allow the user to type something. If it's emepty, it'll use the default option intead
pub fn input_non_empty(prompt: &str, default: &str) -> Result<String> {
    Input::<String>::with_theme(&theme::theme())
        .with_prompt(prompt)
        .default(default.to_string())
        .validate_with(|input: &String| {
            if input.trim().is_empty() {
                Err("Value cannot be empty")
            } else {
                Ok(())
            }
        })
        .interact_text()
        .map(|s| s.trim().to_string())
        .context("Failed to read text input")
}

fn format_default_size_input(mib: u64) -> String {
    if mib == 0 {
        "0".to_string()
    } else if mib.is_multiple_of(1024 * 1024) {
        format!("{}T", mib / (1024 * 1024))
    } else if mib.is_multiple_of(1024) {
        format!("{}G", mib / 1024)
    } else {
        format!("{mib}M")
    }
}

pub fn input_size_mib(prompt: &str, default_mib: u64) -> Result<u64> {
    let default_text = format_default_size_input(default_mib);
    let raw = Input::<String>::with_theme(&theme::theme())
        .with_prompt(prompt)
        .default(default_text)
        .validate_with(|input: &String| storage::parse_size_mib(input).map(|_| ()))
        .interact_text()
        .context("Failed to read size input")?;

    storage::parse_size_mib(&raw).map_err(anyhow::Error::msg)
}

// Allow the user to type thier password. The loop will continue while the password confirmation is
// not the same or the password is empty
pub fn input_password(prompt: &str, confirm_prompt: &str) -> Result<String> {
    loop {
        let pass = Password::with_theme(&theme::theme())
            .with_prompt(prompt)
            .with_confirmation(confirm_prompt, "Passwords do not match. Try again.")
            .interact()
            .context("Failed to read password")?;

        if pass.is_empty() {
            theme::print_error("Password cannot be empty.");
            continue;
        }
        return Ok(pass);
    }
}

pub fn confirm_typed_phrase(prompt: &str, expected: &str) -> Result<bool> {
    let typed: String = Input::with_theme(&theme::theme())
        .with_prompt(format!(
            "{prompt} (type '{expected}' to confirm, or anything else to cancel)"
        ))
        .allow_empty(true)
        .interact_text()
        .context("Failed to read confirmation phrase")?;

    Ok(typed.trim() == expected)
}
