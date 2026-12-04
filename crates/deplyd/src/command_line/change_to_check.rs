//! The change `status pr`, `status commit`, `watch pr` and `watch commit` check:
//! a pull request or a commit.

use crate::command_line::Change;
use crate::terminal;

/// The one change a command was pointed at. `status` reports on it, `watch`
/// waits for it; being a subcommand, it cannot be both at once.
#[derive(Clone)]
pub(crate) enum ChangeToCheck {
    PullRequest(u32),
    Commit(String),
}

impl ChangeToCheck {
    /// `verb` spells the example back the way it was typed: `status pr`, `watch pr`.
    pub(crate) fn from_arguments(change: &Change, verb: &str) -> Self {
        match change {
            Change::Pr { number } => match super::read_pull_request_number(number.as_ref()) {
                Ok(number) => ChangeToCheck::PullRequest(number),
                Err(message) => terminal::stop(&message, &[format!("deplyd {verb} 412")]),
            },
            Change::Commit { reference } => match reference.as_deref().map(str::trim) {
                Some(text) if !text.is_empty() => ChangeToCheck::Commit(text.to_string()),
                _ => terminal::stop(
                    "Which commit?",
                    &[
                        format!("deplyd {verb} a1b2c3d"),
                        "Anything git accepts works: a sha, a branch, a tag, HEAD.".into(),
                    ],
                ),
            },
            Change::Run { .. } => unreachable!("a run is read by read_run_id_or_stop"),
        }
    }
}
