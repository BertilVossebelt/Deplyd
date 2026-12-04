//! Starting a watch in the background, at login or at boot.

use super::watch_length_and_interval;
use crate::command_line;
use crate::commands::spell_duration;
use crate::terminal::{self, DIM, OK};
use anstream::println;
use deplyd_core::command_context::Context;
use deplyd_core::git::Repo;
use std::path::Path;
use std::process::ExitCode;

/// Writes this watch into wherever the machine looks at login. The arguments are
/// this run's own, minus the flag that asked for it. Returns the entry's id.
pub(crate) fn register_at_start(repo: &Repo, at_boot: bool) -> Result<String, String> {
    use deplyd_core::watching::startup_items::{self, Entry};

    let exe = std::env::current_exe()
        .map_err(|error| format!("Could not find deplyd itself: {error}"))?
        .display()
        .to_string();

    let given: Vec<String> = std::env::args().skip(1).collect();
    let root = repo.root().display().to_string();
    let args = command_line::args_for_startup(&given, &root);

    // Asking twice should not mean two of them at every start.
    let held: Vec<Entry> = startup_items::all()
        .into_iter()
        .filter(|entry| entry.at_boot == at_boot)
        .collect();
    if let Some(existing) = startup_items::matching(&held, &root, &args) {
        let mut existing = existing.clone();
        if !existing.enabled {
            existing = startup_items::set_enabled(&existing.id, true)?;
        }
        startup_already(&existing);
        return Ok(existing.id);
    }

    let id = startup_items::new_id(std::process::id());
    let written = if at_boot {
        startup_items::install_at_boot(&id, &exe)?
    } else {
        startup_items::install(&id, &exe)?.display().to_string()
    };
    let entry = Entry {
        id: id.clone(),
        args,
        repo: repo.root().display().to_string(),
        enabled: true,
        created_at: deplyd_core::watching::watcher_records::now(),
        os_file: written.clone(),
        at_boot,
    };
    entry
        .save()
        .map_err(|error| format!("Wrote {written}, but not its record: {error}"))?;

    startup_registered(&entry);
    Ok(id)
}

/// Hands the whole watch over to a detached copy of deplyd and returns. The
/// child gets this command line with the background flag dropped and its id
/// added, so it runs the watch that was asked for, not a reconstruction.
pub(crate) fn start_in_background(
    context: &Context,
    repo: &Repo,
    plan: &watch_length_and_interval::WatchPlan,
    startup_id: String,
) -> ExitCode {
    use deplyd_core::watching::watcher_records::{self, Watcher};

    // One in, the stalest out: the directory stays bounded for someone who
    // starts watchers and never lists them.
    watcher_records::tidy();

    let id = watcher_records::new_id(std::process::id());
    let log = watcher_records::directory().join(format!("{id}.log"));

    let given: Vec<String> = std::env::args().skip(1).collect();
    let args = command_line::args_for_watcher(&given, &repo.root().display().to_string());

    // Written before the child exists: it looks its own record up on the way in,
    // and one that arrives late is a watcher that never heartbeats, never hears
    // a stop, and cannot be listed.
    let mut watcher = Watcher {
        id: id.clone(),
        pid: 0,
        repo: repo.root().display().to_string(),
        environment: context.environment.clone(),
        author: context.author.clone().unwrap_or_default(),
        every_secs: plan.every.as_secs(),
        started_at: watcher_records::now(),
        last_seen: watcher_records::now(),
        last_look: None,
        stop_requested: false,
        stopped_at: None,
        log: log.display().to_string(),
        startup_id,
        args,
    };
    if let Err(error) = watcher.save() {
        terminal::stop(
            &format!("Could not write its record: {error}"),
            &[
                "Nothing was started: a watcher nothing can list or stop is worse".into(),
                "than no watcher at all.".into(),
            ],
        );
    }
    if let Err(why) = launch_watcher(&mut watcher, None) {
        terminal::stop(&why, &[]);
    }

    watcher_started(&watcher);
    ExitCode::SUCCESS
}

/// Starts the watch a saved record describes, as a detached copy of deplyd.
pub(crate) fn launch_watcher(
    watcher: &mut deplyd_core::watching::watcher_records::Watcher,
    replaces: Option<&str>, // a watcher it waits for to stop before its first look
) -> Result<(), String> {
    let mut args = watcher.args.clone();
    args.extend(["--watcher-id".to_string(), watcher.id.clone()]);
    if let Some(replaces) = replaces {
        args.extend(["--replaces".to_string(), replaces.to_string()]);
    }
    match deplyd_core::gateway::start_detached::respawn(&args, Path::new(&watcher.log)) {
        Ok(pid) => {
            watcher.pid = pid;
            let _ = watcher.save();
            Ok(())
        }
        Err(error) => {
            // The record exists but nothing is running, so it is closed off
            // rather than left looking like something that went quiet.
            watcher.mark_stopped();
            Err(error.to_string())
        }
    }
}

pub fn watcher_started(watcher: &deplyd_core::watching::watcher_records::Watcher) {
    println!();
    println!(
        "{OK}Watching in the background{OK:#}  {DIM}{}{DIM:#}",
        watcher.id
    );
    println!();
    println!(
        "  {DIM}every {}{DIM:#}",
        spell_duration(std::time::Duration::from_secs(watcher.every_secs))
    );
    println!("  {DIM}saying what it sees into {}{DIM:#}", watcher.log);
    println!();
    println!("  {OK}deplyd list watchers{OK:#}{DIM}            what is running{DIM:#}");
    println!(
        "  {OK}deplyd watch stop {}{OK:#}{DIM}  when you have had enough{DIM:#}",
        watcher.id
    );
    println!();
}

pub fn startup_registered(entry: &deplyd_core::watching::startup_items::Entry) {
    println!();
    println!(
        "{OK}It will start at {} too{OK:#}  {DIM}{}{DIM:#}",
        if entry.at_boot { "boot" } else { "login" },
        entry.id
    );
    println!();
    println!("  {DIM}{}{DIM:#}", entry.os_file);
    println!();
}

/// It was already asked for. Said rather than silently done again, because the
/// file deplyd would have written cannot be taken back.
pub fn startup_already(entry: &deplyd_core::watching::startup_items::Entry) {
    println!();
    println!(
        "{OK}Already starts at {}{OK:#}  {DIM}{}{DIM:#}",
        if entry.at_boot { "boot" } else { "login" },
        entry.id
    );
    println!();
    println!("  {DIM}{}{DIM:#}", entry.os_file);
    println!("  {DIM}Nothing new was written; deplyd list watchers lists them.{DIM:#}");
    println!();
}
