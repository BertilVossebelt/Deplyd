//! Whose changes a report is about.

use crate::command_line;
use crate::command_line::{Change, Command, WatchAction};
use crate::terminal;
use deplyd_core::git::Repo;
use deplyd_core::settings::Settings;

/// The author a command filters on. Only status and watch filter, so only they
/// stop without one; config shows the one it would use.
pub(crate) fn author_for(
    command: &Command,
    options: &command_line::Options,
    settings: &Settings,
    repo: &Repo,
) -> Option<String> {
    if options.anyone {
        return None;
    }
    match command {
        Command::Status {
            change: Some(Change::Run { .. } | Change::Pr { .. } | Change::Commit { .. }),
            ..
        } => None,
        // Waiting for one change needs no author; one that is known still filters the events.
        Command::Watch {
            action: Some(WatchAction::Pr { .. } | WatchAction::Commit { .. }),
            ..
        } => find_author(&options.author, settings, repo),
        Command::Status { .. } | Command::Watch { .. } => {
            Some(resolve_author(&options.author, settings, repo))
        }
        Command::Config { action: None, .. } => find_author(&options.author, settings, repo),
        _ => None,
    }
}

fn find_author(requested: &Option<String>, settings: &Settings, repo: &Repo) -> Option<String> {
    if let Some(author) = requested.clone().filter(|a| !a.trim().is_empty()) {
        return Some(author);
    }
    if let Some(author) = settings.author.clone().filter(|a| !a.trim().is_empty()) {
        return Some(author);
    }
    repo.config("user.name")
}

fn resolve_author(requested: &Option<String>, settings: &Settings, repo: &Repo) -> String {
    if let Some(author) = find_author(requested, settings, repo) {
        return author;
    }

    // git log --author='' matches everyone, reporting their work as yours.
    terminal::stop(
        "No author to filter on.",
        &[
            "Pass one with -A <name>, or keep one with: deplyd remember author <name>".into(),
            "It normally comes from git config user.name, which is not set here.".into(),
        ],
    )
}
