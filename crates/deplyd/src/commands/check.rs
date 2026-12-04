//! `deplyd check`.

use crate::terminal;
use anstream::println;
use deplyd_core::gateway::check_the_guard;
use deplyd_core::settings::Settings;

/// `check`: what the gateway allows, and whether this binary still obeys it.
pub(crate) fn show_self_check() {
    println!();
    println!(
        "{}deplyd read-only self-check{:#}",
        terminal::ACCENT,
        terminal::ACCENT
    );
    println!();

    for result in check_the_guard::run() {
        let (mark, style) = if result.passed {
            ("PASS", terminal::OK)
        } else {
            ("FAIL", terminal::BAD)
        };
        println!(
            "  {:<20}{style}{mark}{style:#}  {}",
            result.name, result.detail
        );
    }

    println!();
    println!(
        "  writes on disk      inside {}",
        deplyd_core::settings::config_directory().display()
    );
    println!(
        "                      defaults, watcher records and logs, and what config init writes"
    );

    // Named separately because it is the one write outside deplyd's own
    // directory, and "only inside" would be a comfortable lie.
    let booted = deplyd_core::watching::startup_items::all();
    match deplyd_core::watching::startup_items::os_location() {
        Ok(_) if !booted.is_empty() => {
            let count = booted.len();
            let plural = if count == 1 { "entry" } else { "entries" };
            println!("  and at login, boot  {count} {plural}, each where you asked:");
            for entry in &booted {
                println!("                      {}", entry.os_file);
            }
            println!("                      written when you asked with --at-login or --at-boot");
        }
        Ok(where_) => {
            println!("  and at login, boot  nothing. --at-login would write one into");
            println!("                      {}", where_.display());
            println!("                      --at-boot a scheduled task, or a lingering user unit");
        }
        Err(_) => {}
    }
    println!("  the one git write   fetch, which updates your own remote-tracking refs");
    println!("                      nothing is sent, and a fetch cannot change a remote");

    // deplyd still only reads, but it will start these, and what they do is not
    // deplyd's to promise.
    let hooks = Settings::load().hooks;
    if hooks.is_empty() {
        println!("  hooks               none registered, so nothing else is ever started");
    } else {
        println!(
            "  hooks               {} registered, started on what a watcher sees",
            hooks.len()
        );
        for path in &hooks {
            println!("                      {path}");
        }
        println!("                      deplyd starts these; what they do is yours");
    }
    println!();
    println!(
        "{}  These ran just now, against the code compiled into this binary,{:#}",
        terminal::DIM,
        terminal::DIM
    );
    println!(
        "{}  not against source sitting beside it.{:#}",
        terminal::DIM,
        terminal::DIM
    );
    println!();
}
