//! Printing what each hook said.

use crate::terminal::leave;
use crate::terminal::{self, ACCENT, BAD, DIM, OK};
use anstream::println;
use std::io::Write;

/// What came of kicking them. `loud` prints a heading; a watcher passes false,
/// because it is already printing a stream and a heading per event would bury it.
pub fn hook_results(results: &[(String, Result<String, String>)], loud: bool) {
    if loud {
        println!();
        println!("{ACCENT}Kicked {} hook(s){ACCENT:#}", results.len());
    }
    let mark = terminal::glyphs();
    for (path, outcome) in results {
        match outcome {
            Ok(_) => println!("  {OK}{}{OK:#}  {DIM}{path}{DIM:#}", mark.ok),
            Err(why) => println!(
                "  {BAD}{}{BAD:#}  {path}\n     {BAD}{}{BAD:#}",
                mark.bad,
                terminal::clean(why)
            ),
        }
    }
    if loud {
        println!();
    }
}

/// A note and a stop that is not a failure: something was done, and here is the
/// state it left behind.
pub fn stop_free(message: &str, hooks: &[String]) -> ! {
    println!();
    println!("{OK}{message}{OK:#}");
    if hooks.is_empty() {
        println!();
        println!("{DIM}No hooks left.{DIM:#}");
    } else {
        println!();
        for path in hooks {
            println!("{DIM}  {path}{DIM:#}");
        }
    }
    println!();
    let _ = std::io::stdout().flush();
    leave(0);
}
