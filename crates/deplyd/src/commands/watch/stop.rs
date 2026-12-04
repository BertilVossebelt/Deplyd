//! `deplyd watch stop`.

use crate::commands::spell_duration;
use crate::terminal::{self, DIM, OK};
use anstream::println;

/// Finds the newest watcher a boot entry started, so a "next boot" row's id
/// still has a log to show.
pub(crate) fn find_latest_started_by_entry(
    id: &str,
) -> Option<deplyd_core::watching::watcher_records::Watcher> {
    let entry = deplyd_core::watching::startup_items::find(id).ok()?;
    // all() is newest first.
    deplyd_core::watching::watcher_records::all()
        .into_iter()
        .find(|watcher| watcher.startup_id == entry.id)
}

/// Stops a background watcher and keeps it from coming back at boot, whether the
/// id names the watcher or the boot entry that starts it.
pub(crate) fn stop_watcher_or_boot_entry(id: &str) {
    use deplyd_core::watching::{startup_items, watcher_records};

    let hint = ["deplyd list watchers lists them.".to_string()];
    let (watcher, entry) = match (watcher_records::find(id), startup_items::find(id)) {
        // Both names for one thing: the entry and the watcher it started.
        (Ok(watcher), Ok(entry)) if watcher.startup_id == entry.id => (Some(watcher), Some(entry)),
        (Ok(_), Ok(_)) => terminal::stop(&format!("{id} names more than one."), &hint),
        (Ok(watcher), Err(_)) => {
            // An empty id would match every entry as a prefix.
            let entry = Some(watcher.startup_id.as_str())
                .filter(|id| !id.is_empty())
                .and_then(|id| startup_items::find(id).ok());
            (Some(watcher), entry)
        }
        (Err(_), Ok(entry)) => (None, Some(entry)),
        (Err(why), Err(_)) => terminal::stop(&why, &hint),
    };

    let mut live: Vec<String> = Vec::new();
    if let Some(watcher) = watcher.filter(watcher_records::Watcher::is_live) {
        live.push(watcher.id);
    }
    // Every watcher the entry started goes too, not only the one named.
    let held = watcher_records::all();
    let started = entry
        .iter()
        .flat_map(|entry| watcher_records::started_by(&held, &entry.id));
    for watcher in started {
        if !live.contains(&watcher.id) {
            live.push(watcher.id.clone());
        }
    }

    let enabled = entry.filter(|entry| entry.enabled);
    if live.is_empty() && enabled.is_none() {
        let message = format!("{id} is not running, and does not start at boot.");
        terminal::stop(&message, &hint);
    }

    for id in &live {
        match watcher_records::request_stop(id) {
            Ok(watcher) => watcher_stopping(&watcher),
            Err(why) => terminal::stop(&why, &hint),
        }
    }
    if let Some(entry) = enabled {
        match startup_items::set_enabled(&entry.id, false) {
            Ok(entry) => startup_disabled(&entry),
            Err(why) => terminal::stop(&why, &hint),
        }
    }
}

pub fn watcher_stopping(watcher: &deplyd_core::watching::watcher_records::Watcher) {
    println!();
    println!("{OK}Asked {} to stop{OK:#}", watcher.id);
    println!();
    println!(
        "  {DIM}It notices on its next look, so up to {} from now.{DIM:#}",
        spell_duration(std::time::Duration::from_secs(watcher.every_secs))
    );
    println!("  {DIM}deplyd never kills anything; it asks and the watcher goes.{DIM:#}");
    println!();
}

pub fn startup_disabled(entry: &deplyd_core::watching::startup_items::Entry) {
    println!();
    let when = if entry.at_boot { "boot" } else { "login" };
    println!("{OK}{} will not start at {when}{OK:#}", entry.id);
    println!();
    println!("  {DIM}It stays where it is; deplyd does not delete.{DIM:#}");
    println!("  {DIM}{}{DIM:#}", entry.os_file);
    println!("  {DIM}Remove it by hand if you want it gone for good, or run the watch{DIM:#}");
    println!("  {DIM}with --at-{when} again to turn it back on.{DIM:#}");
    println!();
}
