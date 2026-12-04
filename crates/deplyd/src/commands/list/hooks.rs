//! `deplyd list hooks`.

use crate::terminal::{self, ACCENT, BAD, DIM, OK};
use anstream::println;

/// The registered hooks, and where they live.
pub fn hooks(paths: &[String]) {
    println!();
    if paths.is_empty() {
        println!("{DIM}No hooks. A watcher has nothing to kick.{DIM:#}");
        println!();
        println!("  {OK}deplyd hooks add <script>{OK:#}");
        println!(
            "  {DIM}It is handed one JSON event on stdin, every time something happens.{DIM:#}"
        );
        println!();
        return;
    }

    println!("{ACCENT}Hooks ({}){ACCENT:#}", paths.len());
    for path in paths {
        let there = std::path::Path::new(path).is_file();
        let (mark, style) = if there {
            (terminal::glyphs().ok, OK)
        } else {
            (terminal::glyphs().bad, BAD)
        };
        println!("  {style}{mark}{style:#}  {path}");
        if !there {
            println!("     {BAD}no longer there, so it will be skipped{BAD:#}");
        }
    }
    println!();
    println!("{DIM}Each is started with one JSON event on stdin, never through a shell.{DIM:#}");
    println!();
}
