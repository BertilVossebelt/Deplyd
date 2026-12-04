//! Printing the verdict on one change.

use crate::terminal::{self, ACCENT, BAD, BOLD, DIM, OK, WARN, WebBase};
use anstream::println;
use deplyd_core::targets::TargetSet;
use deplyd_core::verdict::{Change, PullRequestReport, PullRequestTargetReport, Status};

/// `pr` and `commit`: is this change deployd, and if not, why not.
pub fn change(targets: &TargetSet, report: &PullRequestReport, web: &WebBase) {
    // No commit at all: the change was not found.
    if report.status == Status::Unknown && report.commit.is_empty() {
        match &report.change {
            Change::Commit { sha } => {
                println!("{WARN}commit {sha} : not found.{WARN:#}");
                println!("{DIM}No such commit in this clone. Fetch, then run this again.{DIM:#}");
            }
            Change::PullRequest { number } => {
                println!("{WARN}PR #{number} : not found.{WARN:#}");
                println!("{DIM}No such pull request, or no access to it.{DIM:#}");
            }
        }
        println!();
        return;
    }

    // A commit is not a pull request and must not be labelled as one: it has no
    // number, no merge state and nothing to link to but itself.
    let (label, url) = match &report.change {
        Change::Commit { sha } => (
            format!("commit {}", sha.chars().take(9).collect::<String>()),
            web.commit(sha),
        ),
        Change::PullRequest { number } => (format!("PR #{number}"), web.pull_request(*number)),
    };

    let heading = terminal::link(&label, &url);
    println!(
        "{ACCENT}{heading}  {}{ACCENT:#}",
        terminal::fit(&report.title, label.len() + 2)
    );

    // Not merged, so nothing to judge per target.
    if report.status == Status::NotDeplyd && report.targets.is_empty() {
        unmerged(report);
        return;
    }

    let short: String = report.commit.chars().take(7).collect();
    let linked = terminal::link(&short, &web.commit(&report.commit));
    let width = terminal::FIELD;
    match report.commit_source {
        Some(deplyd_core::verdict::CommitSource::Api) => {
            println!("  {DIM}{:<width$} {linked}{DIM:#}", "merge");
        }
        Some(_) => {
            println!(
                "  {DIM}{:<width$} {linked}  matched on the subject, the API being unavailable{DIM:#}",
                "merge"
            )
        }
        // A commit was named outright, so saying where it came from would be noise.
        None => {}
    }
    println!();

    // Deplyd could not look at the change at all.
    if report.status == Status::Unknown && report.targets.is_empty() {
        println!();
        for reason in &report.reasons {
            println!("{WARN}  UNKNOWN - {}{WARN:#}", terminal::clean(reason));
        }
        println!();
        return;
    }

    if report.status == Status::NotCovered {
        not_covered(targets, report);
        return;
    }

    let width = targets.label_width();
    for entry in &report.targets {
        pull_request_target(entry, width, web);
    }
    println!();
}

fn unmerged(report: &PullRequestReport) {
    println!();
    for reason in &report.reasons {
        println!("{BAD}  NOT DEPLYD - {}{BAD:#}", terminal::clean(reason));
    }
    if report.state == "OPEN" && !report.branch.is_empty() {
        println!("{DIM}  branch {}{DIM:#}", terminal::clean(&report.branch));
    }
    println!();
}

/// Either the change really is outside everything that deploys, or a scope is wrong.
/// Those look identical from one line, so show the comparison that was made.
fn not_covered(targets: &TargetSet, report: &PullRequestReport) {
    println!();
    println!("{WARN}  NOT COVERED - it changed nothing inside any deployed target{WARN:#}");
    println!();
    println!("{DIM}  Targets considered:{DIM:#}");

    let width = targets.label_width();
    let mut unscoped = 0;
    for target in &targets.targets {
        if target.scope.is_empty() {
            unscoped += 1;
            println!(
                "{DIM}    {:<width$}  covers everything, yet matched nothing{DIM:#}",
                terminal::clean(&target.label)
            );
        } else {
            println!(
                "{DIM}    {:<width$}  covers {}{DIM:#}",
                terminal::clean(&target.label),
                terminal::clean(&target.scope.join(", "))
            );
        }
    }

    println!();
    println!("{DIM}  Files it changed:{DIM:#}");
    for file in &report.files {
        println!("{DIM}    {}{DIM:#}", terminal::fit(file, 4));
    }

    println!();
    if unscoped > 0 {
        println!(
            "{WARN}  A target above covers everything and still matched nothing, so this is{WARN:#}"
        );
        println!("{WARN}  a bug in deplyd rather than a scope to fix.{WARN:#}");
    } else {
        println!(
            "{DIM}  If a path above should belong to a target, its scope is wrong. Set it:{DIM:#}"
        );
        println!();
        println!("    deplyd config init");
        println!(
            "{DIM}    then edit scopes so the right target lists the path, for example:{DIM:#}"
        );

        let example_label = targets
            .targets
            .first()
            .map(|t| terminal::clean(&t.label))
            .unwrap_or_else(|| "API".into());
        // The first file with a directory above it: a root-level file would print an
        // empty scope.
        let example_path = report
            .files
            .iter()
            .find_map(|file| {
                let parent = std::path::Path::new(file).parent()?;
                let text = parent.to_string_lossy().replace('\\', "/");
                (!text.is_empty()).then_some(text)
            })
            .or_else(|| report.files.first().cloned())
            .map(|path| terminal::clean(&path))
            .unwrap_or_else(|| "src/whatever".into());

        println!("      \"scopes\": {{ \"{example_label}\": [\"{example_path}\"] }}");
    }
    println!();
}

fn pull_request_target(entry: &PullRequestTargetReport, width: usize, web: &WebBase) {
    let mark = terminal::glyphs();
    let label = terminal::clean(&entry.label);
    let verdict = 12;
    let gap = verdict + 2;

    // Uncertainty never takes the colour reserved for a bad answer.
    let (glyph, style) = match entry.status {
        Status::Verified | Status::Deplyd => (mark.ok, OK),
        Status::NotDeplyd => (mark.bad, BAD),
        _ => (mark.warn, WARN),
    };
    let word = status_word(entry.status);

    // The first reason shares the verdict's line, the rest go below it.
    let mut reasons = entry.reasons.iter().map(|reason| terminal::clean(reason));
    let first = reasons.next().unwrap_or_default();
    println!("  {BOLD}{label:<width$}{BOLD:#}  {style}{glyph} {word:<verdict$}{style:#} {first}");
    for reason in reasons {
        println!("  {:<width$}  {:<gap$} {DIM}{reason}{DIM:#}", "", "");
    }

    for (index, later) in entry.changed_after.iter().enumerate() {
        let heading = if index == 0 { "changed after" } else { "" };
        let (id, title, pull_request) =
            deplyd_core::change_lists::format_entry(&later.commit, &later.subject);
        let url = match pull_request {
            Some(number) => web.pull_request(number),
            None => web.commit(&later.commit),
        };
        let used = 2 + width + 2 + verdict + 16 + id.len() + 2;
        println!(
            "  {:<width$}  {DIM}{heading:<gap$} {}  {}{DIM:#}",
            "",
            terminal::link(&id, &url),
            terminal::fit(&title, used),
        );
    }
}

fn status_word(status: Status) -> &'static str {
    match status {
        Status::Verified => "VERIFIED",
        Status::Deplyd => "DEPLYD",
        Status::Likely => "LIKELY",
        Status::Uncertain => "UNCERTAIN",
        Status::Unknown => "UNKNOWN",
        Status::Unlikely => "UNLIKELY",
        Status::NotDeplyd => "NOT DEPLYD",
        Status::NotCovered => "NOT COVERED",
    }
}
