//! `deplyd quota`.

use crate::report_inputs;
use crate::report_inputs::test_stubs;
use crate::terminal::{self, BAD, DIM, OK, WARN};
use crate::{DEPLYD_NAME, DEPLYD_OWNER, GITHUB_API};
use anstream::println;
use deplyd_core::gateway::find_github_token;
use deplyd_core::gateway::github_api_requests::ReadOnlyHttp;
use deplyd_core::github::GitHub;
use std::process::ExitCode;

/// `quota`: how much of the hourly allowance is left. Worth its own verb because
/// every other verb spends it, and asking costs nothing.
pub(crate) fn show_quota() -> ExitCode {
    // No repository asked for: the allowance belongs to the account, and you may
    // well be asking because something else already refused.
    let github = match test_stubs::FileTransport::from_environment() {
        Some(files) => GitHub::new(Box::new(files), DEPLYD_OWNER.into(), DEPLYD_NAME.into()),
        None => {
            let found = match find_github_token::find() {
                Ok(found) => found,
                Err(error) => terminal::stop(
                    &error.to_string(),
                    &[
                        report_inputs::gh_install_hint().into(),
                        "gh auth login".into(),
                    ],
                ),
            };
            match ReadOnlyHttp::new(found.token, GITHUB_API.to_string()) {
                Ok(http) => GitHub::new(Box::new(http), DEPLYD_OWNER.into(), DEPLYD_NAME.into()),
                Err(error) => terminal::stop(&error.to_string(), &[]),
            }
        }
    };

    match github.quota() {
        Ok(quota) => {
            self::quota(&quota);
            ExitCode::SUCCESS
        }
        Err(error) => terminal::stop(
            &format!("Could not read the allowance: {error}"),
            &["GitHub states it on every answer, including a refusal.".into()],
        ),
    }
}

/// How much of the hourly allowance is left, as a bar and a number. Worth
/// showing because watching spends it: a look costs a request per deploy
/// workflow, and a watcher left overnight is what runs an account dry.
pub fn quota(quota: &deplyd_core::github::Quota) {
    const WIDTH: usize = 28;

    let spent = quota.spent();
    let filled = ((spent * WIDTH as f64).round() as usize).min(WIDTH);
    let style = match spent {
        s if s >= 0.90 => BAD,
        s if s >= 0.70 => WARN,
        _ => OK,
    };

    // Solid blocks where the terminal can draw them, hashes where it cannot.
    let (full, empty) = if terminal::links_supported() {
        ("\u{2588}", "\u{2591}")
    } else {
        ("#", "-")
    };

    println!();
    println!(
        "  {style}{}{style:#}{DIM}{}{DIM:#}  {}/{} left at worst",
        full.repeat(filled),
        empty.repeat(WIDTH - filled),
        quota.remaining,
        quota.limit
    );

    match quota.refills_in() {
        Some(left) => println!("  {DIM}refills in {}{DIM:#}", spell_duration(left)),
        None => println!("  {DIM}refills any moment{DIM:#}"),
    }
    println!();
}

/// "23m", "1h 4m", "45s". Long enough to plan around, short enough to skim.
pub fn spell_duration(left: std::time::Duration) -> String {
    let seconds = left.as_secs();
    let (hours, minutes, rest) = (seconds / 3600, (seconds % 3600) / 60, seconds % 60);
    if hours > 0 {
        format!("{hours}h {minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m")
    } else {
        format!("{rest}s")
    }
}
