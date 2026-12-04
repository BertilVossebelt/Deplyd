//! Printing the live changes of `deplyd status`.

use crate::commands::status::author_cell;
use crate::commands::status::author_width_for;
use crate::commands::status::run::link_for;
use crate::terminal::DATE_WIDTH;
use crate::terminal::{self, ACCENT, BAD, BOLD, DIM, WebBase};
use anstream::println;
use deplyd_core::change_lists::{Status as StatusReport, entry_width};
use deplyd_core::command_context::Context;
use deplyd_core::targets::TargetSet;

/// The default report: an author's changes, deployd and pending.
pub fn status(
    context: &Context,
    targets: &TargetSet,
    report: &StatusReport,
    web: &WebBase,
    depth: usize,
) {
    let mark = terminal::glyphs();
    // Not "PRs": commits pushed straight to a branch appear here too.
    let whose = context.author.as_deref().unwrap_or("everyone");
    let heading = format!("deplyd changes  {}  {whose}", mark.dot);

    // A capped read stopped where it was told to, so the count is a floor. The
    // plus sign is the difference between "355" and "at least 355".
    let floor = report.capped || report.partial;
    let total = format!("{}{}", report.live.len(), if floor { "+" } else { "" });

    if report.live.is_empty() {
        println!("{ACCENT}{heading}{ACCENT:#}  {DIM}none{DIM:#}");
        return;
    }
    if report.page.is_empty() {
        println!(
            "{ACCENT}{heading}{ACCENT:#}  {DIM}{total} in total, nothing left after skipping {}{DIM:#}",
            report.skip
        );
        return;
    }

    let first = report.skip + 1;
    let last = report.skip + report.page.len();
    println!("{ACCENT}{heading}{ACCENT:#}  {DIM}{first}-{last} of {total}{DIM:#}");
    println!();

    let label_width = targets.label_width();
    let id_width = entry_width(&report.page);
    let show_labels = targets.labels_are_informative();
    let names = author_width_for(context.author.as_deref(), report.page.iter());

    for entry in &report.page {
        let reverted = deplyd_core::git::was_reverted(&entry.sha, &report.reverted);
        let suffix = if reverted {
            format!("  {} reverted", mark.bad)
        } else {
            String::new()
        };

        let who = author_cell(entry, names);
        let used = 2
            + if show_labels { label_width + 2 } else { 0 }
            + DATE_WIDTH
            + 2
            + id_width
            + 2
            + who.chars().count()
            + suffix.chars().count();
        let title = terminal::fit(&entry.title, used);
        let linked = link_for(entry, web);
        let pad = id_width.saturating_sub(entry.id.len());

        let label = if show_labels {
            format!(
                "{BOLD}{:<label_width$}{BOLD:#}  ",
                terminal::clean(&entry.label)
            )
        } else {
            String::new()
        };

        if reverted {
            println!(
                "  {label}{DIM}{:<DATE_WIDTH$}{DIM:#}  {linked}{:<pad$}  {DIM}{who}{DIM:#}{BAD}{title}{suffix}{BAD:#}",
                entry.date, ""
            );
        } else {
            println!(
                "  {label}{DIM}{:<DATE_WIDTH$}{DIM:#}  {linked}{:<pad$}  {DIM}{who}{DIM:#}{title}",
                entry.date, ""
            );
        }
    }

    if report.partial && last == report.live.len() {
        println!("  {DIM}more older  {}  --skip {last}{DIM:#}", mark.dot);
    } else if last < report.live.len() {
        println!(
            "  {DIM}{}{} older  {}  --skip {last}{DIM:#}",
            report.live.len() - last,
            if floor { "+" } else { "" },
            mark.dot
        );
    }

    if report.capped {
        println!();
        println!(
            "{DIM}  Stopped after {depth} commits per target. Read further with --depth.{DIM:#}"
        );
    }

    if targets.targets.iter().any(|t| !t.concerns.is_empty()) {
        println!();
        println!(
            "{DIM}  Listed against the last completed deploy; newer ones did not complete.{DIM:#}"
        );
    }

    println!();
}
