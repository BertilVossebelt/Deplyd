//! `deplyd watch startup run`: what the machine runs at login.

use super::start;
use std::process::ExitCode;

/// What the machine calls at login. Starts the watch, or does nothing if it has
/// since been turned off - the file it was told to run stays either way.
pub(crate) fn run_at_startup(id: Option<&str>) -> ExitCode {
    use deplyd_core::watching::startup_items;

    let Some(id) = id.map(str::trim).filter(|id| !id.is_empty()) else {
        return ExitCode::from(2);
    };
    let Ok(entry) = startup_items::find(id) else {
        return ExitCode::from(2);
    };
    if !entry.enabled {
        return ExitCode::SUCCESS;
    }
    // Logging in again without a reboot would otherwise start a second one.
    let held = deplyd_core::watching::watcher_records::all();
    if deplyd_core::watching::watcher_records::started_by(&held, &entry.id)
        .next()
        .is_some()
    {
        return ExitCode::SUCCESS;
    }

    match start::start_boot_entry(&entry) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(2),
    }
}
