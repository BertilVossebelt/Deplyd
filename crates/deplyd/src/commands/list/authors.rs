//! `deplyd list authors`.

use crate::terminal::{self, ACCENT, DIM, WARN};
use anstream::println;

pub fn authors(repo: &deplyd_core::git::Repo) {
    // Local HEAD is whatever this clone has checked out, usually behind.
    let Some(branch) = repo.default_branch() else {
        println!();
        println!("{WARN}Cannot list authors: no default branch ref to count over.{WARN:#}");
        let remote = repo.remote();
        println!(
            "{DIM}{remote}/HEAD, {remote}/main and {remote}/master all failed to resolve.{DIM:#}"
        );
        println!();
        return;
    };

    println!();
    println!("{ACCENT}Authors (commit count, name) on {branch}{ACCENT:#}");
    for (count, name) in repo.authors(&branch) {
        println!("  {count:>6}  {}", terminal::clean(&name));
    }
    println!();
    println!(
        "{DIM}Use any of these with -A. Partial matches work, so a first name is enough.{DIM:#}"
    );
    println!("{DIM}One person can appear under several names; git counts them separately.{DIM:#}");
    println!();
}
