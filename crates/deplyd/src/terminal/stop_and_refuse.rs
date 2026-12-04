//! Stopping with a message and hints, or refusing and going on.

use crate::terminal::{BAD, DIM};
use anstream::eprintln;
use std::io::Write;

/// Something to do on the way out, whichever of the many stops is taken.
///
/// A background watcher has a record other processes read, and `stop` is
/// called from dozens of places between its start and its loop - no runs, no
/// targets, an environment that stopped existing. Marking the record from each
/// would miss one; marking it here misses none. Set once, by the watcher.
pub static BEFORE_LEAVING: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> =
    std::sync::OnceLock::new();

pub fn before_leaving(what: impl Fn() + Send + Sync + 'static) {
    let _ = BEFORE_LEAVING.set(Box::new(what));
}

pub(crate) fn leave(code: i32) -> ! {
    if let Some(what) = BEFORE_LEAVING.get() {
        what();
    }
    std::process::exit(code);
}

/// Always exit 2: deplyd could not run, which is never a verdict.
pub fn stop(message: &str, hints: &[String]) -> ! {
    refuse(message, hints);
    leave(2);
}

/// The same, but it returns, so a caller that owes the shell a different exit
/// code can choose one.
pub fn refuse(message: &str, hints: &[String]) {
    eprintln!();
    for line in message.lines() {
        eprintln!("{BAD}{}{BAD:#}", super::clean(line));
    }
    if !hints.is_empty() {
        eprintln!();
    }
    for hint in hints {
        eprintln!("{DIM}  {}{DIM:#}", super::clean(hint));
    }
    eprintln!();
    let _ = std::io::stderr().flush();
}
