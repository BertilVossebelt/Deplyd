//! `deplyd hooks add`, `remove` and `test`.

use super::print;
use super::run_hooks_for_events;
use crate::command_line::HookAction;
use crate::commands;
use crate::terminal;
use deplyd_core::settings::Settings;
use std::path::PathBuf;

/// `hooks`: the scripts a watcher kicks, and the three things you do to them.
pub(crate) fn hooks(settings: &mut Settings, action: &HookAction) {
    match action {
        HookAction::Add { path } => {
            let full = absolute(path);
            let shown = full.display().to_string();

            if !full.is_file() {
                terminal::stop(
                    &format!("No such file: {shown}"),
                    &["A hook is a script deplyd starts, so it has to be there first.".into()],
                );
            }
            if settings.hooks.iter().any(|held| held == &shown) {
                terminal::stop(
                    &format!("Already a hook: {shown}"),
                    &["deplyd list hooks lists them.".into()],
                );
            }

            settings.hooks.push(shown.clone());
            commands::save_settings(settings);
            print::stop_free(&format!("Added {shown}"), &settings.hooks);
        }
        HookAction::Remove { path } => {
            let shown = absolute(path).display().to_string();
            let before = settings.hooks.len();
            // Matched on the full path, or on what the user typed, because the
            // list prints full paths and people paste what they typed.
            settings.hooks.retain(|held| held != &shown && held != path);

            if settings.hooks.len() == before {
                terminal::stop(
                    &format!("Not a hook: {path}"),
                    &["deplyd list hooks lists them.".into()],
                );
            }
            commands::save_settings(settings);
            print::stop_free(&format!("Removed {shown}"), &settings.hooks);
        }
        HookAction::Test => {
            if settings.hooks.is_empty() {
                terminal::stop(
                    "No hooks registered, so there is nothing to test.",
                    &["deplyd hooks add <script>".into()],
                );
            }
            let sample = deplyd_core::watching::events_between_looks::sample_event_json();
            print::hook_results(
                &run_hooks_for_events::run_hooks(&settings.hooks, &sample),
                true,
            );
        }
    }
}

/// A path as the user typed it, made absolute so the list means one thing from
/// whatever directory a watcher happens to run in.
pub(crate) fn absolute(path: &str) -> PathBuf {
    let given = PathBuf::from(path);
    let full = if given.is_absolute() {
        given
    } else {
        std::env::current_dir()
            .map(|here| here.join(&given))
            .unwrap_or(given)
    };
    // Rebuilt from its parts, so a path typed with forward slashes is not
    // written down half one way and half the other.
    full.components().collect()
}
