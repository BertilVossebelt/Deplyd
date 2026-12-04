//! `deplyd watch log`.

use crate::terminal::{self, ACCENT, DIM};
use anstream::println;

/// The tail of what one watcher said. The first question about a watcher that
/// stopped is always what it last printed.
pub fn watcher_log(watcher: &deplyd_core::watching::watcher_records::Watcher) {
    const LINES: usize = 40;

    println!();
    println!(
        "{ACCENT}{}{ACCENT:#}  {DIM}{}{DIM:#}",
        watcher.id, watcher.log
    );
    println!();

    let Ok(text) = std::fs::read_to_string(&watcher.log) else {
        println!("  {DIM}Nothing written yet.{DIM:#}");
        println!();
        return;
    };
    let lines: Vec<&str> = text.lines().collect();
    let from = lines.len().saturating_sub(LINES);
    if from > 0 {
        println!("  {DIM}... {from} earlier line(s){DIM:#}");
    }
    for line in &lines[from..] {
        println!("  {}", terminal::clean(line));
    }
    println!();
}
