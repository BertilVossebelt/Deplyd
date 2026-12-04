//! `deplyd watch restart`.

use crate::command_line;
use crate::commands::list::describe_watcher;
use crate::commands::spell_duration;
use crate::commands::watch;
use crate::terminal::refuse;
use crate::terminal::{self, DIM, OK};
use anstream::println;

/// Stops background watchers and starts each again from the same command line,
/// so they run the deplyd that is installed now.
pub(crate) fn restart_watchers(id: Option<&str>) {
    use deplyd_core::watching::watcher_records::{self, State, Watcher};

    let hint = ["deplyd list watchers lists them.".to_string()];
    let chosen: Vec<Watcher> = match id.map(str::trim).filter(|id| !id.is_empty()) {
        Some(id) => {
            let watcher =
                watcher_records::find(id).unwrap_or_else(|why| terminal::stop(&why, &hint));
            if !watcher.is_live() {
                let message = format!("{} is not running.", watcher.id);
                terminal::stop(&message, &hint);
            }
            vec![watcher]
        }
        None => watcher_records::all()
            .into_iter()
            .filter(|watcher| watcher.state() == State::Running)
            .collect(),
    };
    if chosen.is_empty() {
        nothing_to_restart();
        return;
    }

    let mut restarting: Vec<(Watcher, Vec<String>)> = Vec::new();
    for watcher in chosen {
        let args = find_args_to_restart(&watcher);
        if args.is_empty() {
            watcher_cannot_restart(&watcher);
        } else {
            restarting.push((watcher, args));
        }
    }
    if restarting.is_empty() {
        return;
    }

    restarting_watchers(restarting.len());
    let longest = restarting
        .iter()
        .map(|(watcher, _)| watcher.every_secs)
        .max();
    for (index, (old, args)) in restarting.into_iter().enumerate() {
        // Ids are time and pid, and these all start from one process in one second.
        let id = watcher_records::new_id(std::process::id().wrapping_add(index as u32));
        let log = watcher_records::directory().join(format!("{id}.log"));
        let mut watcher = Watcher {
            id,
            pid: 0,
            started_at: watcher_records::now(),
            last_seen: watcher_records::now(),
            last_look: None,
            stop_requested: false,
            stopped_at: None,
            log: log.display().to_string(),
            args,
            ..old.clone()
        };
        let started = watcher
            .save()
            .map_err(|error| format!("Could not write its record: {error}"))
            .and_then(|()| watch::default::launch_watcher(&mut watcher, Some(&old.id)));
        if let Err(why) = started {
            let message = format!("{} did not start again, so it keeps running: {why}", old.id);
            terminal::refuse(&message, &[]);
            continue;
        }
        // One that finished in the meantime has nothing left to stop.
        let _ = watcher_records::request_stop(&old.id);
        watcher_restarted(&old, &watcher);
    }
    restart_takeover(longest.unwrap_or(0));
}

/// Finds the command line to start a watcher again with: its own, or the one its
/// boot entry keeps for a watcher started before deplyd remembered it. Empty
/// when there is neither.
fn find_args_to_restart(watcher: &deplyd_core::watching::watcher_records::Watcher) -> Vec<String> {
    if !watcher.args.is_empty() {
        return watcher.args.clone();
    }
    if watcher.startup_id.is_empty() {
        return Vec::new();
    }
    let Ok(entry) = deplyd_core::watching::startup_items::find(&watcher.startup_id) else {
        return Vec::new();
    };
    let mut given = entry.args;
    given.extend(["--startup-id".to_string(), entry.id]);
    command_line::args_for_watcher(&given, &entry.repo)
}

pub fn nothing_to_restart() {
    println!("{DIM}No watchers running, so nothing to restart.{DIM:#}");
}

pub fn watcher_cannot_restart(watcher: &deplyd_core::watching::watcher_records::Watcher) {
    refuse(
        &format!("{} cannot be restarted, so it keeps running.", watcher.id),
        &[
            "It was started before deplyd remembered how. Stop it and start it again:".into(),
            format!("deplyd watch stop {}", watcher.id),
        ],
    );
}

pub fn restarting_watchers(count: usize) {
    let watchers = if count == 1 { "watcher" } else { "watchers" };
    println!();
    println!("{OK}Restarting {count} {watchers}{OK:#}");
}

pub fn restart_takeover(longest_every: u64) {
    println!(
        "  {DIM}Each takes over once the old one stops, up to {} from now.{DIM:#}",
        spell_duration(std::time::Duration::from_secs(longest_every))
    );
    println!();
}

pub fn watcher_restarted(
    old: &deplyd_core::watching::watcher_records::Watcher,
    new: &deplyd_core::watching::watcher_records::Watcher,
) {
    let mark = terminal::glyphs();
    println!(
        "  {OK}{} {:<12}{OK:#} {DIM}was {}, {}{DIM:#}",
        mark.ok,
        new.id,
        old.id,
        describe_watcher(new)
    );
}
