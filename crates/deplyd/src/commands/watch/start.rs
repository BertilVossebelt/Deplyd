//! `deplyd watch start`: what boot runs to start a watcher.

use crate::commands::list::describe_boot_watch;
use crate::terminal::{self, DIM, OK};
use anstream::println;

/// `watch start`: starts a watch that starts at boot now, without waiting for the
/// next boot.
pub(crate) fn run_boot_entry(id: Option<&str>) {
    let hint = ["deplyd list watchers lists them.".to_string()];
    let Some(id) = id.map(str::trim).filter(|id| !id.is_empty()) else {
        terminal::stop("Which one?", &hint);
    };
    let entry = deplyd_core::watching::startup_items::find(id)
        .unwrap_or_else(|why| terminal::stop(&why, &hint));
    // Turned off is not an error: systemd would mark the unit failed at every boot.
    if !entry.enabled {
        boot_entry_not_started(&entry);
        return;
    }
    let held = deplyd_core::watching::watcher_records::all();
    if let Some(running) =
        deplyd_core::watching::watcher_records::started_by(&held, &entry.id).next()
    {
        let message = format!("{} is already running, as {}.", entry.id, running.id);
        terminal::stop(&message, &hint);
    }
    if let Err(why) = start_boot_entry(&entry) {
        terminal::stop(&why, &[]);
    }
    boot_entry_started(&entry);
}

/// Starts the watch a boot entry keeps, as a detached copy of deplyd.
pub(crate) fn start_boot_entry(
    entry: &deplyd_core::watching::startup_items::Entry,
) -> Result<(), String> {
    // entry.id, not the argument: `find` accepts a prefix, so `watch start abc`
    // for abc123 would write into abc.log while everything else says abc123.
    let log = deplyd_core::watching::startup_items::directory().join(format!("{}.log", entry.id));
    let mut args = entry.args.clone();
    args.extend(["--startup-id".to_string(), entry.id.clone()]);
    deplyd_core::gateway::start_detached::respawn(&args, &log)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

pub fn boot_entry_started(entry: &deplyd_core::watching::startup_items::Entry) {
    println!();
    println!("{OK}Started {}{OK:#}", entry.id);
    println!();
    println!("  {DIM}{}{DIM:#}", describe_boot_watch(&entry.args));
    println!("  {DIM}deplyd list watchers shows it once it has taken its first look.{DIM:#}");
    println!();
}

pub fn boot_entry_not_started(entry: &deplyd_core::watching::startup_items::Entry) {
    println!();
    let when = if entry.at_boot { "boot" } else { "login" };
    println!(
        "{} no longer starts at {when}, so nothing was started.",
        entry.id
    );
    println!();
    println!("  {DIM}Run the watch with --at-{when} again to turn it back on.{DIM:#}");
    println!();
}
