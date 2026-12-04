//! `deplyd watch stop`, `restart` and `log`: managing the watchers that run.

use super::log;
use super::restart;
use super::stop;
use crate::command_line::WatchAction;
use crate::terminal;

/// `watchers`: what is running in the background, and how to stop it.
pub(crate) fn watchers(action: &WatchAction) {
    use deplyd_core::watching::watcher_records;

    match action {
        WatchAction::Stop { id } => {
            let Some(id) = id.as_deref().filter(|id| !id.trim().is_empty()) else {
                terminal::stop(
                    "Which watcher?",
                    &["deplyd list watchers lists them.".into()],
                );
            };
            stop::stop_watcher_or_boot_entry(id);
        }
        WatchAction::Restart { id } => restart::restart_watchers(id.as_deref()),
        WatchAction::Log { id } => {
            let Some(id) = id.as_deref().filter(|id| !id.trim().is_empty()) else {
                terminal::stop(
                    "Which watcher?",
                    &["deplyd list watchers lists them.".into()],
                );
            };
            let found = watcher_records::find(id)
                .or_else(|why| stop::find_latest_started_by_entry(id).ok_or(why));
            match found {
                Ok(watcher) => log::watcher_log(&watcher),
                Err(why) => terminal::stop(&why, &["deplyd list watchers lists them.".into()]),
            }
        }
        // Everything else `watch` can be asked is handled before this point.
        WatchAction::Pr { .. }
        | WatchAction::Commit { .. }
        | WatchAction::Start { .. }
        | WatchAction::Startup { .. } => {
            unreachable!("handled earlier")
        }
    }
}
