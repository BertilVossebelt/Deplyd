//! Printing the reports, verdicts and watch events. Nothing here decides.

use std::io::Write;

use anstream::{eprintln, println};

use deplyd_core::context::Context;
use deplyd_core::report::{Entry, Status as StatusReport, entry_width};
use deplyd_core::targets::{ServerCommit, ShaSource, Target, TargetSet};
use deplyd_core::verdict::{
    Change, PullRequestReport, PullRequestTargetReport, Status, TargetStatus,
};

use crate::term::{self, ACCENT, BAD, BOLD, DIM, OK, WARN, WebBase};

/// Where the values of `config` start, and where they start inside a section.
const LABEL: usize = 17;
const ROW: usize = LABEL - 2;

/// "2026-09-24 10:58".
const DATE_WIDTH: usize = 16;

pub struct Output {
    pub json: bool,
}

impl Output {
    /// Progress chatter, on stderr so it never lands in a redirected document.
    pub fn note(&self, text: &str) {
        if self.json {
            return;
        }
        eprintln!("{DIM}{}{DIM:#}", term::clean(text));
    }
}

/// Something to do on the way out, whichever of the many stops is taken.
///
/// A background watcher has a record other processes read, and `stop` is
/// called from dozens of places between its start and its loop - no runs, no
/// targets, an environment that stopped existing. Marking the record from each
/// would miss one; marking it here misses none. Set once, by the watcher.
static BEFORE_LEAVING: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> =
    std::sync::OnceLock::new();

pub fn before_leaving(what: impl Fn() + Send + Sync + 'static) {
    let _ = BEFORE_LEAVING.set(Box::new(what));
}

fn leave(code: i32) -> ! {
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
        eprintln!("{BAD}{}{BAD:#}", term::clean(line));
    }
    if !hints.is_empty() {
        eprintln!();
    }
    for hint in hints {
        eprintln!("{DIM}  {}{DIM:#}", term::clean(hint));
    }
    eprintln!();
    let _ = std::io::stderr().flush();
}

/// What each target is running, and whether that can be trusted.
/// Names vary wildly, and a column grown to the longest one would push titles
/// off the screen.
const AUTHOR_WIDTH: usize = 16;

/// The width to give the author column, or None when the report is one author's
/// and saying so on every row would be noise.
fn author_width_for<'a>(
    author: Option<&str>,
    entries: impl Iterator<Item = &'a deplyd_core::report::Entry>,
) -> Option<usize> {
    if author.is_some() {
        return None;
    }
    let widest = entries
        .map(|entry| entry.author.chars().count())
        .max()
        .unwrap_or(0);
    Some(widest.min(AUTHOR_WIDTH))
}

/// The author, padded to the column, or nothing when there is no column.
fn author_cell(entry: &deplyd_core::report::Entry, width: Option<usize>) -> String {
    match width {
        Some(width) => format!("{:<width$}  ", term::truncate(&entry.author, width)),
        None => String::new(),
    }
}

/// How much of a list to show. `-T` and `-S` page every list, not just one.
#[derive(Clone, Copy)]
pub struct Page {
    pub take: usize,
    pub skip: usize,
}

/// What each target has waiting, in target order, and how much of it to show.
pub struct Pending {
    /// `None` for a target with no default branch to compare against.
    pub lists: Vec<Option<Vec<Entry>>>,
    pub page: Page,
}

pub fn target_summary(
    context: &Context,
    targets: &TargetSet,
    repo: &deplyd_core::repo::Repo,
    web: &WebBase,
    pending: Option<&Pending>,
) {
    let mark = term::glyphs();

    println!();
    if !context.environment.is_empty() {
        let count = targets.targets.len();
        let plural = if count == 1 { "target" } else { "targets" };
        println!(
            "{DIM}{}  {}  {count} {plural}{DIM:#}",
            context.environment, mark.dot
        );
        println!();
    }

    for (target_index, target) in targets.targets.iter().enumerate() {
        let scope = if target.scope.is_empty() {
            "everything".to_string()
        } else {
            term::clean(&target.scope.join(", "))
        };
        println!(
            "  {BOLD}{}{BOLD:#}  {DIM}{scope}{DIM:#}",
            term::clean(&target.label)
        );

        verdict_line(target, repo, web, &mark);

        // Why it is uncertain comes first: it is the reason the line above said so.
        for (index, concern) in target.concerns.iter().enumerate() {
            let label = if index == 0 { "because" } else { "" };
            field_styled(
                label,
                &format!("run {} {}", concern.run_id, term::clean(&concern.state)),
                WARN,
            );
        }
        for (index, step) in target.failed_steps.iter().enumerate() {
            let label = if index == 0 { "because" } else { "" };
            field_styled(label, &format!("step failed: {}", term::clean(step)), WARN);
        }
        if !target.sha_warning.is_empty() {
            field_styled("because", &term::clean(&target.sha_warning), WARN);
        }
        if target.sha_source == ShaSource::DeploymentRecord {
            field_styled(
                "because",
                "the run log was unavailable, so this is what the deployment names",
                WARN,
            );
        }
        server_field(target.server.as_ref());

        let kind = if target.sha_source == ShaSource::Deployment {
            "deployment"
        } else {
            "run"
        };
        field(
            kind,
            &term::link(&target.run_id.to_string(), &target.run_url),
        );

        // One per line: a workflow can skip a dozen, and a run-on line hides which.
        for (index, step) in target.skipped.iter().enumerate() {
            let label = if index == 0 { "skipped" } else { "" };
            field_styled(label, &step_text(step), WARN);
        }

        if let Some(pending) = pending {
            let list = pending.lists.get(target_index).and_then(Option::as_ref);
            pending_for_target(context, web, list, pending.page);
        }

        println!();
    }
}

/// What the version endpoint said. A failed request is a note, not a warning.
fn server_field(server: Option<&ServerCommit>) {
    match server {
        Some(ServerCommit::Matches(commit)) => {
            field("server", &format!("runs {}", term::clean(commit)))
        }
        Some(ServerCommit::Differs(commit)) => field_styled(
            "because",
            &format!("the server runs {}", term::clean(commit)),
            WARN,
        ),
        Some(ServerCommit::Unreadable(why)) => {
            field("server", &format!("could not ask: {}", term::clean(why)))
        }
        None => {}
    }
}

fn step_text(step: &str) -> String {
    term::fit(step, 4 + term::FIELD + 1)
}

/// A labelled row. The value column lines up with the commit on the verdict line.
fn field(label: &str, value: &str) {
    field_styled(label, value, DIM);
}

fn field_styled(label: &str, value: &str, style: anstyle::Style) {
    let width = term::FIELD;
    println!("    {DIM}{label:<width$}{DIM:#} {style}{value}{style:#}");
}

/// The verdict, the commit it is about, and what that commit was.
fn verdict_line(
    target: &Target,
    repo: &deplyd_core::repo::Repo,
    web: &WebBase,
    mark: &term::Glyphs,
) {
    let (glyph, word, style) = if target.uncertain() {
        (mark.warn, "UNCERTAIN", WARN)
    } else if target.verified() {
        (mark.ok, "VERIFIED", OK)
    } else {
        (mark.ok, "DEPLYD", OK)
    };

    let (short, committed, subject) = commit_parts(repo, &target.sha);

    // The deploy's time, not the commit's: "when did this go live" is the
    // question. The commit's date stands in only when GitHub said nothing.
    let when = deplyd_core::when::local_minute(&target.deployed_at).unwrap_or(committed);

    let linked = term::link(&short, &web.commit(&target.sha));
    let width = term::FIELD;

    // 2 indent + glyph + space + word column + space, then sha, date and subject.
    let used = 2 + 2 + width + 1 + short.len() + 2 + when.len() + 2;
    println!(
        "  {style}{glyph} {word:<width$}{style:#} {linked}  {DIM}{when}{DIM:#}  {}",
        term::fit(&subject, used)
    );
}

/// The commit as git describes it: short sha, minute-precision date, subject.
fn commit_parts(repo: &deplyd_core::repo::Repo, sha: &str) -> (String, String, String) {
    let short: String = sha.chars().take(7).collect();
    let Ok(output) = repo.run(
        deplyd_core::gateway::git::Verb::Log,
        &[
            "-1",
            "--format=%h%x09%cd%x09%s",
            // See report.rs: every time deplyd prints is in the reader's zone,
            // not whichever one the commit happened to record.
            "--date=format-local:%Y-%m-%d %H:%M",
            sha,
        ],
    ) else {
        return (short, String::new(), String::new());
    };
    let Some(line) = output.ok.then(|| output.first_line()).flatten() else {
        return (short, String::new(), String::new());
    };
    let mut parts = line.splitn(3, '\t');
    (
        parts.next().unwrap_or(&short).to_string(),
        parts.next().unwrap_or_default().to_string(),
        parts.next().unwrap_or_default().to_string(),
    )
}

fn pending_for_target(context: &Context, web: &WebBase, pending: Option<&Vec<Entry>>, page: Page) {
    let Some(all) = pending else {
        field_styled(
            "pending",
            "cannot tell, no default branch to compare against",
            WARN,
        );
        return;
    };

    if all.is_empty() {
        return;
    }

    let pending: Vec<_> = all.iter().skip(page.skip).take(page.take).collect();
    if pending.is_empty() {
        field_styled(
            "pending",
            &format!(
                "{} in total, nothing left after skipping {}",
                all.len(),
                page.skip
            ),
            DIM,
        );
        return;
    }

    let names = author_width_for(context.author.as_deref(), pending.iter().copied());
    entry_rows("pending", &pending, names, web, WARN);

    let last = page.skip + pending.len();
    if last < all.len() {
        let mark = term::glyphs();
        field_styled(
            "",
            &format!("{} more  {}  --skip {last}", all.len() - last, mark.dot),
            DIM,
        );
    }
}

/// One row per change, the label on the first only.
fn entry_rows(
    label: &str,
    entries: &[&Entry],
    names: Option<usize>,
    web: &WebBase,
    style: anstyle::Style,
) {
    let id_width = entries.iter().map(|e| e.id.len()).max().unwrap_or(0);
    for (index, entry) in entries.iter().enumerate() {
        let label = if index == 0 { label } else { "" };
        let linked = link_for(entry, web);
        let pad = id_width.saturating_sub(entry.id.len());
        let who = author_cell(entry, names);
        let used = 4 + term::FIELD + 1 + id_width + 2 + who.chars().count();
        field_styled(
            label,
            &format!(
                "{linked}{:<pad$}  {who}{}",
                "",
                term::fit(&entry.title, used)
            ),
            style,
        );
    }
}

/// The recent deploy runs, newest first, with the ID that `status run` takes.
pub fn runs(context: &Context, runs: &[deplyd_core::github::Run], repo: &deplyd_core::repo::Repo) {
    let mark = term::glyphs();

    println!();
    if runs.is_empty() {
        println!(
            "{ACCENT}No {}deploy runs found.{ACCENT:#}",
            context.environment_phrase()
        );
        println!();
        return;
    }
    println!(
        "{DIM}Recent {}deploy runs, newest first{DIM:#}",
        context.environment_phrase()
    );
    println!();

    let titles: Vec<String> = runs
        .iter()
        .map(|run| {
            // A deployment outside Actions has no run number.
            let name = term::clean(&run.name);
            if run.from_deployment {
                format!("{name} (deployment)")
            } else {
                format!("{name} #{}", run.run_number)
            }
        })
        .collect();
    let title_width = titles.iter().map(String::len).max().unwrap_or(0);
    let id_width = runs
        .iter()
        .map(|run| run.id.to_string().len())
        .max()
        .unwrap_or(0);

    for (run, title) in runs.iter().zip(&titles) {
        let (glyph, style) = if run.succeeded() {
            (mark.ok, OK)
        } else if run.completed() {
            (mark.bad, BAD)
        } else {
            (mark.warn, WARN)
        };
        let id = run.id.to_string();
        let linked = term::link(&id, &run.html_url);
        let padding = " ".repeat(id_width - id.len());
        let when = deplyd_core::when::local_minute(run.started_at()).unwrap_or_default();
        let (short, _, subject) = commit_parts(repo, &run.head_sha);
        let used = 2 + id_width + 2 + DATE_WIDTH + 2 + 1 + 2 + title_width + 2 + short.len() + 2;
        println!(
            "  {linked}{padding}  {DIM}{when:<DATE_WIDTH$}{DIM:#}  {style}{glyph}{style:#}  {title:<title_width$}  {DIM}{short}  {}{DIM:#}",
            term::fit(&subject, used)
        );
    }

    println!();
    println!("{DIM}deplyd status run <id> shows what a run brought.{DIM:#}");
    println!();
}

/// What one run deployed to each target, and the changes it brought since the
/// deploy before it.
pub fn run(
    context: &Context,
    run: &deplyd_core::github::Run,
    deployed: &TargetSet,
    earlier: &TargetSet,
    lists: &[Option<Vec<Entry>>],
    repo: &deplyd_core::repo::Repo,
    web: &WebBase,
) {
    let mark = term::glyphs();
    let linked_run = term::link(&format!("run {}", run.id), &run.html_url);

    println!();
    let count = deployed.targets.len();
    let plural = if count == 1 { "target" } else { "targets" };
    println!(
        "{DIM}{}{linked_run}  {}  {count} {plural}{DIM:#}",
        context.environment_phrase(),
        mark.dot
    );
    println!();

    for (target, list) in deployed.targets.iter().zip(lists) {
        let scope = if target.scope.is_empty() {
            "everything".to_string()
        } else {
            term::clean(&target.scope.join(", "))
        };
        println!(
            "  {BOLD}{}{BOLD:#}  {DIM}{scope}{DIM:#}",
            term::clean(&target.label)
        );
        verdict_line(target, repo, web, &mark);

        let Some(previous) = earlier.get(&target.label) else {
            field_styled(
                "before",
                "not among the recent runs, so what it brought is unknown",
                WARN,
            );
            println!();
            continue;
        };
        let (short, _, subject) = commit_parts(repo, &previous.sha);
        let linked = term::link(&short, &web.commit(&previous.sha));
        let when = deplyd_core::when::local_minute(&previous.deployed_at).unwrap_or_default();
        let used = 4 + term::FIELD + 1 + short.len() + 2 + when.len() + 2;
        field_styled(
            "before",
            &format!("{linked}  {when}  {}", term::fit(&subject, used)),
            DIM,
        );

        let entries: Vec<&Entry> = list.iter().flatten().collect();
        if entries.is_empty() {
            field("brought", "nothing new for this target");
        } else {
            let names = author_width_for(None, entries.iter().copied());
            entry_rows("brought", &entries, names, web, anstyle::Style::new());
        }
        println!();
    }
}

fn link_for(entry: &deplyd_core::report::Entry, web: &WebBase) -> String {
    match entry.pull_request {
        Some(number) => term::link(&entry.id, &web.pull_request(number)),
        None => term::link(&entry.id, &web.commit(&entry.sha)),
    }
}

/// The default report: an author's changes, deployd and pending.
pub fn status(
    context: &Context,
    targets: &TargetSet,
    report: &StatusReport,
    web: &WebBase,
    depth: usize,
) {
    let mark = term::glyphs();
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
        let reverted = deplyd_core::history::was_reverted(&entry.sha, &report.reverted);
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
        let title = term::fit(&entry.title, used);
        let linked = link_for(entry, web);
        let pad = id_width.saturating_sub(entry.id.len());

        let label = if show_labels {
            format!(
                "{BOLD}{:<label_width$}{BOLD:#}  ",
                term::clean(&entry.label)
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

/// `pr` and `commit`: is this change deployd, and if not, why not.
pub fn change(targets: &TargetSet, report: &PullRequestReport, web: &WebBase) {
    if report.status == Status::NotFound {
        match &report.change {
            Change::Commit { sha } => {
                println!("{WARN}commit {sha} : not found.{WARN:#}");
                println!("{DIM}No such commit in this clone.{DIM:#}");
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

    let heading = term::link(&label, &url);
    println!(
        "{ACCENT}{heading}  {}{ACCENT:#}",
        term::fit(&report.title, label.len() + 2)
    );

    if report.status == Status::NotMerged {
        unmerged(report);
        return;
    }

    let short: String = report.commit.chars().take(7).collect();
    let linked = term::link(&short, &web.commit(&report.commit));
    let width = term::FIELD;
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

    if report.status == Status::CommitMissingLocally {
        println!();
        println!("{WARN}  The merge commit {short} is not in your local clone.{WARN:#}");
        println!("{DIM}  Fetch, then run this again.{DIM:#}");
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
    match report.state.as_str() {
        "OPEN" => {
            println!("{WARN}  NOT MERGED - still open, so it cannot be deployed{WARN:#}");
            if !report.branch.is_empty() {
                println!("{DIM}  branch {}{DIM:#}", term::clean(&report.branch));
            }
        }
        "CLOSED" => println!("{WARN}  NOT MERGED - closed without merging{WARN:#}"),
        other => println!(
            "{WARN}  NOT MERGED - state is {}, with no merge commit{WARN:#}",
            term::clean(other)
        ),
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
                term::clean(&target.label)
            );
        } else {
            println!(
                "{DIM}    {:<width$}  covers {}{DIM:#}",
                term::clean(&target.label),
                term::clean(&target.scope.join(", "))
            );
        }
    }

    println!();
    println!("{DIM}  Files it changed:{DIM:#}");
    for file in &report.files {
        println!("{DIM}    {}{DIM:#}", term::fit(file, 4));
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
            .map(|t| term::clean(&t.label))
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
            .map(|path| term::clean(&path))
            .unwrap_or_else(|| "src/whatever".into());

        println!("      \"scopes\": {{ \"{example_label}\": [\"{example_path}\"] }}");
    }
    println!();
}

fn pull_request_target(entry: &PullRequestTargetReport, width: usize, web: &WebBase) {
    let mark = term::glyphs();
    let deployed: String = entry.deployed_commit.chars().take(7).collect();
    let linked = term::link(&deployed, &web.commit(&entry.deployed_commit));
    let label = term::clean(&entry.label);
    let verdict = 12;

    match entry.status {
        TargetStatus::NotDeplyd => {
            println!(
                "  {BOLD}{:<width$}{BOLD:#}  {BAD}{} {:<verdict$}{BAD:#} {DIM}deployed {linked}{DIM:#}",
                label, mark.bad, "NOT DEPLYD"
            );
            if let Some(was_live) = &entry.was_live {
                let short: String = was_live.commit.chars().take(7).collect();
                let commit = term::link(&short, &web.commit(&was_live.commit));
                let run = term::link(&was_live.run_id.to_string(), &was_live.run_url);
                let when =
                    deplyd_core::when::local_minute(&was_live.deployed_at).unwrap_or_default();
                println!(
                    "  {:<width$}  {WARN}{:<gap$} in {commit} by run {run} on {when}, rolled back since{WARN:#}",
                    "",
                    "was live",
                    gap = verdict + 2
                );
            }
        }
        TargetStatus::DeplydAsCopy => {
            let Some(copy) = &entry.copy else { return };
            let caveat = if entry.uncertain {
                format!("{WARN}  {} see UNCERTAIN above{WARN:#}", mark.warn)
            } else {
                String::new()
            };
            println!(
                "  {BOLD}{:<width$}{BOLD:#}  {OK}{} {:<verdict$}{OK:#} in {linked} {DIM}as a copy{DIM:#}{caveat}",
                label,
                mark.ok,
                deployed_word(entry)
            );
            let detail = if copy.commit.is_empty() {
                format!("{}: {}", copy.how, copy.subject)
            } else {
                format!("{} {}: {}", copy.how, copy.commit, copy.subject)
            };
            let used = 2 + width + 2 + 2 + verdict + 1;
            println!(
                "  {:<width$}  {:<gap$} {DIM}{}{DIM:#}",
                "",
                "",
                term::fit(&detail, used),
                gap = verdict + 2
            );
            // Rare enough to warn about rather than call uncertain.
            if copy.commit.is_empty() {
                println!(
                    "  {:<width$}  {:<gap$} {WARN}{} no commit to look for reverts of{WARN:#}",
                    "",
                    "",
                    mark.warn,
                    gap = verdict + 2
                );
            }
            partly_reverted(entry, width, verdict + 2);
        }
        TargetStatus::Reverted => {
            println!(
                "  {BOLD}{:<width$}{BOLD:#}  {BAD}{} {:<verdict$}{BAD:#} {DIM}undone before {linked}{DIM:#}",
                label, mark.bad, "REVERTED"
            );
            for revert in &entry.reverts {
                let used = 2 + width + 2 + verdict + 6 + revert.commit.len() + 2;
                println!(
                    "  {:<width$}  {:<gap$} {BAD}by {}  {}{BAD:#}",
                    "",
                    "",
                    term::clean(&revert.commit),
                    term::fit(&revert.subject, used),
                    gap = verdict + 2
                );
            }
        }
        TargetStatus::Deplyd => {
            // The caveat is yellow though the verdict is green: uncertainty never
            // takes the colour reserved for a bad answer.
            if entry.uncertain {
                // A partial revert is explained on the lines below, not in the target's block.
                let pointer = if entry.reverts.is_empty() {
                    "see UNCERTAIN above"
                } else {
                    "see below"
                };
                println!(
                    "  {BOLD}{:<width$}{BOLD:#}  {OK}{} {:<verdict$}{OK:#} in {linked}{WARN}  {} {pointer}{WARN:#}",
                    label,
                    mark.ok,
                    deployed_word(entry),
                    mark.warn
                );
            } else {
                println!(
                    "  {BOLD}{:<width$}{BOLD:#}  {OK}{} {:<verdict$}{OK:#} in {linked}",
                    label,
                    mark.ok,
                    deployed_word(entry)
                );
            }
            partly_reverted(entry, width, verdict + 2);

            for (index, later) in entry.changed_after.iter().enumerate() {
                let heading = if index == 0 { "changed after" } else { "" };
                let (id, title, pull_request) =
                    deplyd_core::report::format_entry(&later.commit, &later.subject);
                let url = match pull_request {
                    Some(number) => web.pull_request(number),
                    None => web.commit(&later.commit),
                };
                let used = 2 + width + 2 + verdict + 16 + id.len() + 2;
                println!(
                    "  {:<width$}  {DIM}{heading:<gap$} {}  {}{DIM:#}",
                    "",
                    term::link(&id, &url),
                    term::fit(&title, used),
                    gap = verdict + 2
                );
            }
        }
    }
}

/// A line for each revert that undid only some of the change's files in the target.
fn partly_reverted(entry: &PullRequestTargetReport, width: usize, gap: usize) {
    let mark = term::glyphs();
    for revert in &entry.reverts {
        let used = 2 + width + 2 + gap + 22 + revert.commit.len() + 2;
        println!(
            "  {:<width$}  {:<gap$} {WARN}{} partly reverted by {}  {}{WARN:#}",
            "",
            "",
            mark.warn,
            term::clean(&revert.commit),
            term::fit(&revert.subject, used)
        );
    }
}

fn deployed_word(entry: &PullRequestTargetReport) -> &'static str {
    if entry.verified { "VERIFIED" } else { "DEPLYD" }
}

/// `environments`: what `-E` accepts, and where each name came from.
pub fn environments(context: &Context) {
    println!();
    if context.environments.is_empty() {
        println!("{ACCENT}No named environments.{ACCENT:#}");
        println!("{DIM}This repo deploys without naming environments, which is fine.{DIM:#}");
        println!(
            "{DIM}Run deplyd with no -E. Name them in .deplyd.json if you want them split.{DIM:#}"
        );
        println!();
        return;
    }

    println!("{ACCENT}Environments{ACCENT:#}");
    let width = context
        .environments
        .iter()
        .map(String::len)
        .max()
        .unwrap_or(0);

    for name in &context.environments {
        let matched = context.workflows_for_environment(name);
        let shown = term::clean(name);
        let deployments: Vec<&String> = context
            .deployment_environments
            .iter()
            .filter(|deployment| {
                let (kind, _) = deplyd_core::context::split_deployment_environment(deployment);
                deplyd_core::context::resolve_alias(kind) == *name
            })
            .collect();
        if deployments.is_empty() {
            println!("  {shown:<width$}  {} workflow(s)", matched.len());
        } else {
            println!(
                "  {shown:<width$}  {} workflow(s), {} deployment environment(s)",
                matched.len(),
                deployments.len()
            );
        }
        for deployment in deployments {
            println!(
                "{DIM}  {:<width$}    {}{DIM:#}",
                "",
                term::clean(deployment)
            );
        }
        for index in matched {
            println!(
                "{DIM}  {:<width$}    {}{DIM:#}",
                "",
                term::clean(&context.facts[index].file)
            );
        }
    }

    println!();
    println!("{DIM}Use any of these, or a prefix: deplyd -E <name>{DIM:#}");
    println!();
}

/// `config`: what detection concluded, so it can be checked before being trusted.
pub fn config(context: &Context) {
    let workflows: Vec<_> = context.environment_facts().collect();
    let needing_log = workflows.iter().filter(|fact| fact.needs_log()).count();

    let selected = if context.environment.is_empty() {
        "none".to_string()
    } else {
        term::clean(&context.environment)
    };
    let environments = if context.environments.len() > 1 {
        let all = term::clean(&context.environments.join(", "));
        format!("  {DIM}(of {all}){DIM:#}")
    } else {
        String::new()
    };

    println!();
    println!("{:<LABEL$} {}", "Repo", shown_path(&context.repo_root));
    println!("{:<LABEL$} {selected}{environments}", "Environment");
    println!(
        "{:<LABEL$} {}",
        "Author",
        context.author.as_deref().unwrap_or("everyone")
    );
    println!();
    println!("{ACCENT}Deploy workflows ({}){ACCENT:#}", workflows.len());

    let mut groups: Vec<(String, Vec<&str>)> = Vec::new();
    for fact in &workflows {
        let scope = if fact.working_directories.is_empty() {
            "(no scope)".to_string()
        } else {
            fact.working_directories.join(", ")
        };
        match groups.iter_mut().find(|(name, _)| *name == scope) {
            Some((_, files)) => files.push(&fact.file),
            None => groups.push((scope, vec![&fact.file])),
        }
    }
    groups.sort_by(|a, b| b.0.cmp(&a.0));

    for (scope, files) in groups {
        for (index, file) in files.iter().enumerate() {
            let shown = if index == 0 { scope.as_str() } else { "" };
            println!("  {:<ROW$} {}", term::clean(shown), term::clean(file));
        }
    }

    if !context.deployment_environments.is_empty() {
        println!();
        println!(
            "{ACCENT}Deployments outside Actions ({}){ACCENT:#}",
            context.deployment_environments.len()
        );
        for name in &context.deployment_environments {
            let label = term::clean(&deplyd_core::targets::deployment_label(name));
            println!("  {label:<ROW$} {}", term::clean(name));
        }
    }

    let scopes = context
        .overrides
        .as_ref()
        .map(|overrides| &overrides.scopes)
        .filter(|scopes| !scopes.is_empty());
    if let Some(scopes) = scopes {
        println!();
        println!("{ACCENT}Scopes set by hand{ACCENT:#}");
        for (label, paths) in scopes {
            let covers = if paths.is_empty() {
                "everything".to_string()
            } else {
                term::clean(&paths.join(", "))
            };
            println!("  {:<ROW$} {covers}", term::clean(label));
        }
    }

    let commit_source = if needing_log == 0 {
        "the run's own ref".to_string()
    } else if needing_log == workflows.len() {
        "the run log (the workflows deploy a branch input or call other workflows)".to_string()
    } else {
        format!(
            "the run log for {needing_log} of {}, the run's own ref for the rest",
            workflows.len()
        )
    };

    println!();
    println!("{ACCENT}Auto-configuration{ACCENT:#}");
    println!("  {:<ROW$} {commit_source}", "commit from");
    println!(
        "  {:<ROW$} {}",
        "ignored jobs",
        term::clean(&context.ignore_jobs.join(", "))
    );
    println!(
        "  {:<ROW$} {} runs per workflow",
        "look back", context.look_back
    );
    if !context.target_jobs.is_empty() {
        println!(
            "  {:<ROW$} {}",
            "target jobs",
            term::clean(&context.target_jobs.join(", "))
        );
    }
    let sync_branches = if context.sync_branches().is_empty() {
        "none".to_string()
    } else {
        term::clean(&context.sync_branches().join(", "))
    };
    println!("  {:<ROW$} {sync_branches}", "sync branches");
    let grouped = if context.group_merged_commits() {
        "on"
    } else {
        "off"
    };
    println!("  {:<ROW$} {grouped}", "group merges");

    println!();
    if context.overrides.is_some() {
        let path = &context.override_location.path;
        let where_it_is = if context.override_location.shared {
            "in the repo"
        } else {
            "beside deplyd"
        };
        println!(
            "{:<LABEL$} {}  {DIM}({where_it_is}){DIM:#}",
            "Overrides",
            term::link(&shown_path(path), &term::file_url(path))
        );
    } else {
        println!(
            "{:<LABEL$} none  {DIM}deplyd config init writes the above to a file you can correct{DIM:#}",
            "Overrides"
        );
    }

    // A workflow that could not be read must not silently vanish: a missing deploy
    // workflow looks exactly like a repository that does not deploy.
    if !context.unreadable.is_empty() {
        println!();
        let mut label = "Unreadable";
        for (file, error) in &context.unreadable {
            println!(
                "{WARN}{label:<LABEL$} {}: {}{WARN:#}",
                term::clean(file),
                term::clean(&error.to_string())
            );
            label = "";
        }
        println!(
            "{DIM}{:<LABEL$} These could not be parsed. Set scopes and environments in .deplyd.json to cover them.{DIM:#}",
            ""
        );
    }

    // Same reasoning: a deploy workflow no environment claims is never reported on.
    let unclaimed = context.unclaimed_deploy_workflows();
    if !unclaimed.is_empty() {
        println!();
        let mut label = "Unclaimed";
        for index in unclaimed {
            println!(
                "{WARN}{label:<LABEL$} {}{WARN:#}",
                term::clean(&context.facts[index].file)
            );
            label = "";
        }
        println!(
            "{DIM}{:<LABEL$} Name the environment in the file name, a job's environment, or .deplyd.json.{DIM:#}",
            ""
        );
    }
    println!();
}

/// A path with the platform's own separators, since git reports forward slashes.
fn shown_path(path: &std::path::Path) -> String {
    let text = path.display().to_string();
    if cfg!(windows) {
        return text.replace('/', "\\");
    }
    text
}

pub fn authors(repo: &deplyd_core::repo::Repo) {
    // Local HEAD is whatever this clone has checked out, usually behind.
    let Some(branch) = repo.default_branch() else {
        println!();
        println!("{WARN}Cannot list authors: no default branch ref to count over.{WARN:#}");
        println!("{DIM}origin/HEAD, origin/main and origin/master all failed to resolve.{DIM:#}");
        println!();
        return;
    };

    println!();
    println!("{ACCENT}Authors (commit count, name) on {branch}{ACCENT:#}");
    for (count, name) in repo.authors(&branch) {
        println!("  {count:>6}  {}", term::clean(&name));
    }
    println!();
    println!(
        "{DIM}Use any of these with -A. Partial matches work, so a first name is enough.{DIM:#}"
    );
    println!("{DIM}One person can appear under several names; git counts them separately.{DIM:#}");
    println!();
}

// --- watching ---------------------------------------------------------------

/// The line a watcher opens with, so it is obvious what it is waiting for and
/// that nothing being printed means nothing is happening.
pub fn watch_opening(
    context: &Context,
    until: Option<&crate::Asked>,
    every: std::time::Duration,
    has_deadline: bool,
) {
    let mark = term::glyphs();
    let whose = context.author.as_deref().unwrap_or("everyone");
    let waiting = match until {
        None => "until you stop it".to_string(),
        Some(crate::Asked::PullRequest(number)) => format!("until PR #{number} is live"),
        Some(crate::Asked::Commit(reference)) => format!("until {reference} is live"),
    };
    let deadline = if has_deadline {
        ", or --for runs out"
    } else {
        ""
    };

    println!();
    println!(
        "{ACCENT}watching  {}  {whose}{ACCENT:#}  {DIM}every {}, {waiting}{deadline}{DIM:#}",
        mark.dot,
        spoken(every)
    );
    println!();
}

/// One event. Human output is a line you can watch scroll past; --json is one
/// object per line, so something else can read it as it arrives.
pub fn watch_event(event: &deplyd_core::watch::Event, json: bool, web: &WebBase) {
    if json {
        if let Ok(line) = serde_json::to_string(event) {
            println!("{line}");
            // A watcher's reader is waiting on this line, not on the process
            // ending, so it cannot sit in a buffer until then.
            let _ = std::io::stdout().flush();
        }
        return;
    }

    let mark = term::glyphs();
    let (glyph, colour) = match event.kind {
        deplyd_core::watch::Kind::DeployStarted => (mark.dot, DIM),
        deplyd_core::watch::Kind::DeploySucceeded => (mark.ok, OK),
        deplyd_core::watch::Kind::DeployFailed => (mark.bad, BAD),
        deplyd_core::watch::Kind::ChangeLive => (mark.ok, OK),
    };

    let linked = term::link(&event.id, &event.url);
    let who = if event.author.is_empty() {
        String::new()
    } else {
        format!("  {DIM}{}{DIM:#}", term::clean(&event.author))
    };
    let _ = web;

    println!(
        "  {DIM}{}{DIM:#}  {colour}{glyph} {:<8}{colour:#}  {BOLD}{}{BOLD:#}  {linked}  {}{who}",
        now_hms(),
        event.kind.as_str().split('.').next_back().unwrap_or(""),
        term::clean(&event.label),
        term::clean(&event.title)
    );
    let _ = std::io::stdout().flush();
}

/// GitHub asked for a pause. Said out loud, because a watcher that went quiet
/// for twenty minutes would otherwise look broken.
pub fn watch_paused(wait: std::time::Duration) {
    println!(
        "  {DIM}{}  GitHub asked deplyd to wait {}s before looking again{DIM:#}",
        now_hms(),
        wait.as_secs()
    );
    let _ = std::io::stdout().flush();
}

/// On stderr, so a JSON watch keeps its stdout clean.
pub fn watch_settings_unread(why: &str) {
    eprintln!(
        "  {DIM}{}  {}; the hooks read before are kicked until it is fixed{DIM:#}",
        now_hms(),
        term::clean(why)
    );
}

pub fn watch_closing(reason: &str) {
    println!();
    println!("{DIM}Stopped: {reason}.{DIM:#}");
    println!();
}

/// A length of time said the way it was typed: 300 seconds is "5m".
fn spoken(length: std::time::Duration) -> String {
    let seconds = length.as_secs();
    match seconds {
        0 => "no time".to_string(),
        s if s % 3600 == 0 => format!("{}h", s / 3600),
        s if s % 60 == 0 => format!("{}m", s / 60),
        s => format!("{s}s"),
    }
}

/// Wall-clock time of day, for a log someone reads as it happens. Only the clock
/// is asked for: deplyd does no calendar arithmetic of its own.
fn now_hms() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or(0);
    let day = seconds % 86_400;
    format!("{:02}:{:02}:{:02}", day / 3600, (day % 3600) / 60, day % 60)
}

/// How much of the hourly allowance is left, as a bar and a number. Worth
/// showing because watching spends it: a look costs a request per deploy
/// workflow, and a watcher left overnight is what runs an account dry.
pub fn quota(quota: &deplyd_core::github::Quota) {
    const WIDTH: usize = 28;

    let spent = quota.spent();
    let filled = ((spent * WIDTH as f64).round() as usize).min(WIDTH);
    let style = match spent {
        s if s >= 0.90 => BAD,
        s if s >= 0.70 => WARN,
        _ => OK,
    };

    // Solid blocks where the terminal can draw them, hashes where it cannot.
    let (full, empty) = if term::links_supported() {
        ("\u{2588}", "\u{2591}")
    } else {
        ("#", "-")
    };

    println!();
    println!(
        "  {style}{}{style:#}{DIM}{}{DIM:#}  {}/{} left at worst",
        full.repeat(filled),
        empty.repeat(WIDTH - filled),
        quota.remaining,
        quota.limit
    );

    match quota.refills_in() {
        Some(left) => println!("  {DIM}refills in {}{DIM:#}", spell_duration(left)),
        None => println!("  {DIM}refills any moment{DIM:#}"),
    }
    println!();
}

/// "23m", "1h 4m", "45s". Long enough to plan around, short enough to skim.
pub fn spell_duration(left: std::time::Duration) -> String {
    let seconds = left.as_secs();
    let (hours, minutes, rest) = (seconds / 3600, (seconds % 3600) / 60, seconds % 60);
    if hours > 0 {
        format!("{hours}h {minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m")
    } else {
        format!("{rest}s")
    }
}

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
            (term::glyphs().ok, OK)
        } else {
            (term::glyphs().bad, BAD)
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

/// What came of kicking them. `loud` prints a heading; a watcher passes false,
/// because it is already printing a stream and a heading per event would bury it.
pub fn hook_results(results: &[(String, Result<String, String>)], loud: bool) {
    if loud {
        println!();
        println!("{ACCENT}Kicked {} hook(s){ACCENT:#}", results.len());
    }
    let mark = term::glyphs();
    for (path, outcome) in results {
        match outcome {
            Ok(_) => println!("  {OK}{}{OK:#}  {DIM}{path}{DIM:#}", mark.ok),
            Err(why) => println!(
                "  {BAD}{}{BAD:#}  {path}\n     {BAD}{}{BAD:#}",
                mark.bad,
                term::clean(why)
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

/// Lists the background watchers, marking the ones that come back at boot.
pub fn watchers(held: &[deplyd_core::watchers::Watcher], booted: &[deplyd_core::startup::Entry]) {
    use deplyd_core::watchers::State;

    // Finished records are kept a month, and the newest ten longer, so there
    // can be dozens. Everything still running, and enough of what finished to
    // be useful.
    const FINISHED_SHOWN: usize = 3;

    let enabled: Vec<_> = booted.iter().filter(|entry| entry.enabled).collect();
    // A boot entry whose watcher is running shows as that watcher's row.
    let waiting: Vec<_> = enabled
        .iter()
        .filter(|entry| {
            deplyd_core::watchers::started_by(held, &entry.id)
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

    let mark = term::glyphs();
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
            deplyd_core::watchers::directory().display()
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
fn starts_when(entry: &deplyd_core::startup::Entry) -> &'static str {
    if entry.at_boot {
        "  at boot"
    } else {
        "  at login"
    }
}

/// Summarises what a watcher looks at, like "production - Ada, every 1m".
fn describe_watcher(watcher: &deplyd_core::watchers::Watcher) -> String {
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
fn describe_boot_watch(args: &[String]) -> String {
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

pub fn watcher_started(watcher: &deplyd_core::watchers::Watcher) {
    println!();
    println!(
        "{OK}Watching in the background{OK:#}  {DIM}{}{DIM:#}",
        watcher.id
    );
    println!();
    println!(
        "  {DIM}every {}{DIM:#}",
        spell_duration(std::time::Duration::from_secs(watcher.every_secs))
    );
    println!("  {DIM}saying what it sees into {}{DIM:#}", watcher.log);
    println!();
    println!("  {OK}deplyd list watchers{OK:#}{DIM}            what is running{DIM:#}");
    println!(
        "  {OK}deplyd watch stop {}{OK:#}{DIM}  when you have had enough{DIM:#}",
        watcher.id
    );
    println!();
}

pub fn watcher_stopping(watcher: &deplyd_core::watchers::Watcher) {
    println!();
    println!("{OK}Asked {} to stop{OK:#}", watcher.id);
    println!();
    println!(
        "  {DIM}It notices on its next look, so up to {} from now.{DIM:#}",
        spell_duration(std::time::Duration::from_secs(watcher.every_secs))
    );
    println!("  {DIM}deplyd never kills anything; it asks and the watcher goes.{DIM:#}");
    println!();
}

pub fn nothing_to_restart() {
    println!("{DIM}No watchers running, so nothing to restart.{DIM:#}");
}

pub fn watcher_cannot_restart(watcher: &deplyd_core::watchers::Watcher) {
    refuse(
        &format!("{} cannot be restarted, so it keeps running.", watcher.id),
        &[
            "It was started before deplyd remembered how. Stop it and start it again:".into(),
            format!("deplyd watch stop {}", watcher.id),
        ],
    );
}

pub fn restarting_watchers(count: usize) {
    let watchers = if count == 1 { "watcher" } else { "watchers" };
    println!();
    println!("{OK}Restarting {count} {watchers}{OK:#}");
}

pub fn restart_takeover(longest_every: u64) {
    println!(
        "  {DIM}Each takes over once the old one stops, up to {} from now.{DIM:#}",
        spell_duration(std::time::Duration::from_secs(longest_every))
    );
    println!();
}

pub fn watcher_restarted(
    old: &deplyd_core::watchers::Watcher,
    new: &deplyd_core::watchers::Watcher,
) {
    let mark = term::glyphs();
    println!(
        "  {OK}{} {:<12}{OK:#} {DIM}was {}, {}{DIM:#}",
        mark.ok,
        new.id,
        old.id,
        describe_watcher(new)
    );
}

/// The tail of what one watcher said. The first question about a watcher that
/// stopped is always what it last printed.
pub fn watcher_log(watcher: &deplyd_core::watchers::Watcher) {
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
        println!("  {}", term::clean(line));
    }
    println!();
}

pub fn startup_registered(entry: &deplyd_core::startup::Entry) {
    println!();
    println!(
        "{OK}It will start at {} too{OK:#}  {DIM}{}{DIM:#}",
        if entry.at_boot { "boot" } else { "login" },
        entry.id
    );
    println!();
    println!("  {DIM}{}{DIM:#}", entry.os_file);
    println!();
}

/// It was already asked for. Said rather than silently done again, because the
/// file deplyd would have written cannot be taken back.
pub fn startup_already(entry: &deplyd_core::startup::Entry) {
    println!();
    println!(
        "{OK}Already starts at {}{OK:#}  {DIM}{}{DIM:#}",
        if entry.at_boot { "boot" } else { "login" },
        entry.id
    );
    println!();
    println!("  {DIM}{}{DIM:#}", entry.os_file);
    println!("  {DIM}Nothing new was written; deplyd list watchers lists them.{DIM:#}");
    println!();
}

pub fn boot_entry_started(entry: &deplyd_core::startup::Entry) {
    println!();
    println!("{OK}Started {}{OK:#}", entry.id);
    println!();
    println!("  {DIM}{}{DIM:#}", describe_boot_watch(&entry.args));
    println!("  {DIM}deplyd list watchers shows it once it has taken its first look.{DIM:#}");
    println!();
}

pub fn boot_entry_not_started(entry: &deplyd_core::startup::Entry) {
    println!();
    println!(
        "{} no longer starts at boot, so nothing was started.",
        entry.id
    );
    println!();
    println!("  {DIM}Run the watch with --at-login or --at-boot again to turn it back on.{DIM:#}");
    println!();
}

pub fn startup_disabled(entry: &deplyd_core::startup::Entry) {
    println!();
    let when = if entry.at_boot { "boot" } else { "login" };
    println!("{OK}{} will not start at {when}{OK:#}", entry.id);
    println!();
    println!("  {DIM}It stays where it is; deplyd does not delete.{DIM:#}");
    println!("  {DIM}{}{DIM:#}", entry.os_file);
    println!("  {DIM}Remove it by hand if you want it gone for good, or run the watch{DIM:#}");
    println!("  {DIM}with --at-{when} again to turn it back on.{DIM:#}");
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(author: &str) -> deplyd_core::report::Entry {
        deplyd_core::report::Entry {
            when: 0,
            author: author.to_string(),
            date: String::new(),
            label: String::new(),
            sha: String::new(),
            id: String::new(),
            pull_request: None,
            title: String::new(),
        }
    }

    #[test]
    fn a_long_name_is_cut_to_the_column() {
        let long = entry("Wolfeschlegelsteinhausenbergerdorff");
        let cell = author_cell(&long, Some(AUTHOR_WIDTH));
        assert_eq!(
            cell.chars().count(),
            AUTHOR_WIDTH + 2,
            "padded to the column"
        );
        assert!(
            cell.trim_end().ends_with('…'),
            "cut, not squeezed: {cell:?}"
        );
    }

    #[test]
    fn the_column_is_only_as_wide_as_the_longest_name() {
        let entries = [entry("Ada"), entry("Grace")];
        assert_eq!(author_width_for(None, entries.iter()), Some(5));
    }

    #[test]
    fn one_authors_report_has_no_column() {
        let entries = [entry("Ada")];
        assert_eq!(author_width_for(Some("Ada"), entries.iter()), None);
        assert_eq!(author_cell(&entries[0], None), "");
    }
}
