//! Running the hooks for each watch event.

use super::print;
use crate::commands::watch;
use deplyd_core::settings::{Settings, settings_path};
use std::path::Path;

/// Kicks every hook with one event, and says how each went. A hook that fails is
/// reported and the rest still run: they are notifications, not steps in a chain.
pub(crate) fn run_hooks(hooks: &[String], payload: &str) -> Vec<(String, Result<String, String>)> {
    hooks
        .iter()
        .map(|path| run_one_hook(path, payload))
        .collect()
}

/// Hands an event to every hook. Called after the event is printed, so what
/// deplyd saw is on screen whatever the hooks do with it. A hook that fails is a
/// notification, not a step the deploy depends on.
/// Takes the hooks from the settings file, or keeps the last ones read when it
/// cannot be read, saying so once per new problem.
pub(crate) fn reread_hooks(hooks: &mut Vec<String>, settings_unread: &mut Option<String>) {
    match Settings::read(&settings_path()) {
        Ok(settings) => {
            *hooks = settings.hooks;
            *settings_unread = None;
        }
        Err(why) => {
            if settings_unread.as_deref() != Some(why.as_str()) {
                watch::default::watch_settings_unread(&why);
            }
            *settings_unread = Some(why);
        }
    }
}

pub(crate) fn kick_hooks(
    hooks: &[String],
    event: &deplyd_core::watching::events_between_looks::Event,
    record: &mut Option<deplyd_core::watching::watcher_records::Watcher>,
    json: bool,
) {
    if hooks.is_empty() {
        return;
    }
    let payload = serde_json::to_string(event).unwrap_or_default();
    let mut failed = Vec::new();

    for path in hooks {
        let (path, outcome) = run_one_hook(path, &payload);
        if outcome.is_err() {
            failed.push((path, outcome));
        }
        // Between hooks, not after all of them: each may take its full timeout,
        // and a watcher that has not stamped reads as lost - then refuses to stop.
        if let Some(watcher) = record.as_mut() {
            watcher.beat();
        }
    }

    if !failed.is_empty() && !json {
        print::hook_results(&failed, false);
    }
}

/// One hook, kicked and reported on.
fn run_one_hook(path: &str, payload: &str) -> (String, Result<String, String>) {
    let outcome = deplyd_core::gateway::run_hook_program::run(
        Path::new(path),
        payload,
        deplyd_core::gateway::run_hook_program::DEFAULT_TIMEOUT,
    );
    let is_powershell = path.to_ascii_lowercase().ends_with(".ps1");
    let told = match outcome {
        Ok(done) if done.ok() => Ok("ok".to_string()),
        // PowerShell writes this category in every language when its execution policy blocks the script.
        Ok(done) if is_powershell && done.stderr.contains("SecurityError") => {
            let message = "PowerShell's execution policy blocks scripts on this machine; \
                 allow them with `Set-ExecutionPolicy -Scope CurrentUser RemoteSigned`";
            Err(message.to_string())
        }
        Ok(done) => {
            let code = done
                .code
                .map(|c| c.to_string())
                .unwrap_or_else(|| "signal".into());
            Err(if done.stderr.is_empty() {
                format!("exit {code}")
            } else {
                format!("exit {code}: {}", done.stderr.lines().next().unwrap_or(""))
            })
        }
        Err(error) => Err(error.to_string()),
    };
    (path.to_string(), told)
}
