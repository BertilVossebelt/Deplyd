//! `--help` and `--version`, and the reading key `--help` shows for the verbs
//! that print verdicts.

use crate::command_line::Cli;
use crate::terminal;
use anstream::println;
use std::process::ExitCode;

/// Prints `--help` or `--version`, which clap hands over as an error, or None for a
/// real mistake.
pub(crate) fn show_help_or_version(error: &clap::Error) -> Option<ExitCode> {
    use clap::error::ErrorKind;

    let asked_for_output = matches!(
        error.kind(),
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
    );
    if !asked_for_output {
        return None;
    }
    let _ = error.print();
    if error.kind() == ErrorKind::DisplayHelp {
        show_reading_key(help_subject().as_deref());
    }
    Some(ExitCode::SUCCESS)
}

/// Which verb's `--help` was asked for, resolved the way clap resolves it so
/// that `deplyd st --help` counts as `status`.
pub(crate) fn help_subject() -> Option<String> {
    let built = <Cli as clap::CommandFactory>::command();
    let word = std::env::args().skip(1).find(|a| !a.starts_with('-'))?;

    if let Some(exact) = built.get_subcommands().find(|s| s.get_name() == word) {
        return Some(exact.get_name().to_string());
    }
    // A prefix counts only while it still names one verb, as at parse time.
    let mut matching = built
        .get_subcommands()
        .filter(|s| s.get_name().starts_with(&word));
    let first = matching.next()?;
    matching
        .next()
        .is_none()
        .then(|| first.get_name().to_string())
}

/// The words the reports use, under the help of the verbs that print them. On
/// the root help this was a wall nobody asked for.
pub(crate) fn show_reading_key(verb: Option<&str>) {
    let (status, watch) = (Some("status") == verb, Some("watch") == verb);
    if !status && !watch {
        return;
    }

    println!();
    println!("{}Per target{:#}", terminal::ACCENT, terminal::ACCENT);
    key(
        terminal::OK,
        "VERIFIED",
        "deployed, and the server says it runs this commit",
    );
    key(
        terminal::OK,
        "DEPLYD",
        "built and released; no newer deploy failing or in flight",
    );
    key(
        terminal::WARN,
        "UNCERTAIN",
        "a newer deploy did not complete, a step failed, the commit is unsure, or the server differs",
    );
    key(
        terminal::WARN,
        "skipped",
        "steps the run skipped - a warning, it does not change the state",
    );

    println!();
    println!("{}Per change{:#}", terminal::ACCENT, terminal::ACCENT);
    key(
        terminal::OK,
        "VERIFIED",
        "DEPLYD, and the server runs the deployed commit",
    );
    key(
        terminal::OK,
        "DEPLYD",
        "in the deploy, also as a copy, and the evidence is clean",
    );
    key(
        terminal::WARN,
        "LIKELY",
        "in the deploy, but some information may be missing",
    );
    key(terminal::WARN, "UNCERTAIN", "the evidence conflicts");
    key(terminal::WARN, "UNKNOWN", "deplyd could not look");
    key(
        terminal::WARN,
        "UNLIKELY",
        "not in the deploy, but some information may be missing",
    );
    key(
        terminal::BAD,
        "NOT DEPLYD",
        "not in the deploy: reverted, not merged, or never there",
    );
    key(
        terminal::WARN,
        "NOT COVERED",
        "it changed no path any target covers",
    );

    println!();
    println!("{}Exit codes{:#}", terminal::ACCENT, terminal::ACCENT);
    if status {
        println!(
            "  {}status pr{:#} and {}status commit{:#} answer with one:",
            terminal::OK,
            terminal::OK,
            terminal::OK,
            terminal::OK
        );
    } else {
        println!(
            "  {}watch pr{:#} and {}watch commit{:#} stop on the one status gives,",
            terminal::OK,
            terminal::OK,
            terminal::OK,
            terminal::OK
        );
        println!("  once it is live, cannot go live, or --for runs out:");
    }
    println!("  0 verified               1 deplyd");
    println!("  2 could not run          3 not deplyd or not covered");
    println!("  7 likely                 8 uncertain");
    println!("  9 unlikely              10 unknown");
    if watch {
        println!("  A watch that waits for nothing in particular exits 0.");
    }
    println!();
}

/// One row of the key: the word in the colour the reports print it, then what
/// it means.
pub(crate) fn key(style: anstyle::Style, word: &str, meaning: &str) {
    println!(
        "  {style}{word:<12}{style:#}{}{meaning}{:#}",
        terminal::DIM,
        terminal::DIM
    );
}
