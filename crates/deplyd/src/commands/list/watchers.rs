//! `deplyd list watchers`: watchers in the background and at login or boot.

use crate::commands::spell_duration;
use crate::terminal::{self, ACCENT, BAD, DIM, OK, WARN};
use anstream::println;

/// Lists the background watchers, marking the ones that come back at boot.
pub fn watchers(
    held: &[deplyd_core::watching::watcher_records::Watcher],
    booted: &[deplyd_core::watching::startup_items::Entry],
) {
    use deplyd_core::watching::watcher_records::State;

    // Finished records are kept a month, and the newest ten longer, so there
    // can be dozens. Everything still running, and enough of what finished to
    // be useful.
    const FINISHED_SHOWN: usize = 3;

    let enabled: Vec<_> = booted.iter().filter(|entry| entry.enabled).collect();
    // A boot entry whose watcher is running shows as that watcher's row.
    let waiting: Vec<_> = enabled
        .iter()
        .filter(|entry| {
            deplyd_core::watching::watcher_records::started_by(held, &entry.id)
                .next()
                .is_none()
        })
        .collect();

    println!();
    if held.is_empty() && waiting.is_empty() {
        println!("{DIM}Nothing watching in the background.{DIM:#}");
        println!();
        println!("  {OK}deplyd watch --background{OK:#}");
        println!();
        return;
    }

    let (live, finished): (Vec<_>, Vec<_>) = held.iter().partition(|w| w.is_live());
    let hidden = finished.len().saturating_sub(FINISHED_SHOWN);

    println!(
        "{ACCENT}Watchers ({} running, {} at login or boot){ACCENT:#}",
        live.len(),
        enabled.len()
    );

    let mark = terminal::glyphs();
    for watcher in &live {
        let (glyph, style, said) = match watcher.state() {
            State::Stopping => (mark.warn, WARN, "stopping"),
            _ => (mark.ok, OK, "running"),
        };
        let entry = enabled.iter().find(|entry| entry.id == watcher.startup_id);
        let tag = entry.map(|entry| starts_when(entry)).unwrap_or_default();
        println!(
            "  {style}{glyph} {:<12}{style:#} {:<10} {DIM}{}{DIM:#}{ACCENT}{tag}{ACCENT:#}",
            watcher.id,
            said,
            describe_watcher(watcher)
        );
        println!("     {DIM}{}{DIM:#}", watcher.repo);
    }

    for entry in &waiting {
        println!(
            "  {DIM}{} {:<12} {:<10} {}{DIM:#}{ACCENT}{}{ACCENT:#}",
            mark.dot,
            entry.id,
            if entry.at_boot {
                "next boot"
            } else {
                "next login"
            },
            describe_boot_watch(&entry.args),
            starts_when(entry)
        );
        println!("     {DIM}{}{DIM:#}", entry.repo);
    }

    for watcher in finished.iter().take(FINISHED_SHOWN) {
        let (glyph, style, said) = match watcher.state() {
            State::Lost => (mark.bad, BAD, "went quiet"),
            _ => (mark.dot, DIM, "stopped"),
        };
        println!(
            "  {style}{glyph} {:<12}{style:#} {:<10} {DIM}{}{DIM:#}",
            watcher.id,
            said,
            describe_watcher(watcher)
        );
        println!("     {DIM}{}{DIM:#}", watcher.repo);
    }

    println!();
    if hidden > 0 {
        println!(
            "{DIM}{hidden} more finished, in {}{DIM:#}",
            deplyd_core::watching::watcher_records::directory().display()
        );
    }
    println!(
        "{DIM}deplyd watch stop <id> also keeps one from coming back at login or boot.{DIM:#}"
    );
    println!("{DIM}deplyd watch restart starts them again on this version.{DIM:#}");
    println!("{DIM}deplyd watch log <id> shows what one last said.{DIM:#}");
    println!();
}

/// The tag that says when an entry starts its watch again.
fn starts_when(entry: &deplyd_core::watching::startup_items::Entry) -> &'static str {
    if entry.at_boot {
        "  at boot"
    } else {
        "  at login"
    }
}

/// Summarises what a watcher looks at, like "production - Ada, every 1m".
pub(crate) fn describe_watcher(
    watcher: &deplyd_core::watching::watcher_records::Watcher,
) -> String {
    let whose = if watcher.author.is_empty() {
        "everyone"
    } else {
        watcher.author.as_str()
    };
    let every = spell_duration(std::time::Duration::from_secs(watcher.every_secs));
    if watcher.environment.is_empty() {
        return format!("{whose}, every {every}");
    }
    format!("{} - {whose}, every {every}", watcher.environment)
}

/// Shows the watch a boot entry starts, without the flags every entry carries.
pub(crate) fn describe_boot_watch(args: &[String]) -> String {
    let mut shown: Vec<&str> = Vec::new();
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        match arg.as_str() {
            "--background" | "-B" => {}
            "--repo-path" => skip_next = true,
            _ => shown.push(arg),
        }
    }
    shown.join(" ")
}
