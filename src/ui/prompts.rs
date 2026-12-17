//! Auxiliar functions using `dialoguer` to the user interact with the Program

use anyhow::{Context, Result};
use dialoguer::{Confirm, Input, MultiSelect, Password, Select};

use crate::ui::theme;

/// It helps separete what is a global option (aka `ManualShell` and `Back`) from what is a specific option
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuOutcome {
    Selected(usize),
    ManualShell,
    Back,
}

pub fn select_menu(
    prompt: &str,
    items: &[String],
    default: usize,
    allow_back: bool,
) -> Result<MenuOutcome> {
    let mut display_items = items.to_vec();
    let shell_idx = display_items.len();
    display_items.push("[Open manual shell]".to_string());

    let back_idx = allow_back.then(|| {
        let idx = display_items.len();
        display_items.push("[Back]".to_string());
        idx
    });

    let safe_default = default.min(display_items.len().saturating_sub(1));

    let chosen = Select::with_theme(&theme::theme())
        .with_prompt(prompt)
        .items(&display_items)
        .default(safe_default)
        .interact()
        .context("Failed to read menu selection")?;

    if chosen == shell_idx {
        Ok(MenuOutcome::ManualShell)
    } else if back_idx == Some(chosen) {
        Ok(MenuOutcome::Back)
    } else {
        Ok(MenuOutcome::Selected(chosen))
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

pub fn input_u64(prompt: &str, default: u64) -> Result<u64> {
    Input::<u64>::with_theme(&theme::theme())
        .with_prompt(prompt)
        .default(default)
        .interact_text()
        .context("Failed to read numeric input")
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
