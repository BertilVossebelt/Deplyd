//! The target blocks that `status`, `status pr` and `status commit` print.

use crate::commands::status::run::link_for;
use crate::terminal::field;
use crate::terminal::field_styled;
use crate::terminal::step_text;
use crate::terminal::{self, BOLD, DIM, OK, WARN, WebBase};
use anstream::println;
use deplyd_core::change_lists::Entry;
use deplyd_core::command_context::Context;
use deplyd_core::targets::{ServerCommit, ShaSource, Target, TargetSet};

/// What each target is running, and whether that can be trusted.
/// Names vary wildly, and a column grown to the longest one would push titles
/// off the screen.
pub(crate) const AUTHOR_WIDTH: usize = 16;

/// Up to this many skipped steps are listed by name. More only get a count.
const SKIPPED_SHOWN: usize = 3;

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

/// The width to give the author column, or None when the report is one author's
/// and saying so on every row would be noise.
pub(crate) fn author_width_for<'a>(
    author: Option<&str>,
    entries: impl Iterator<Item = &'a deplyd_core::change_lists::Entry>,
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
pub(crate) fn author_cell(
    entry: &deplyd_core::change_lists::Entry,
    width: Option<usize>,
) -> String {
    match width {
        Some(width) => format!("{:<width$}  ", terminal::truncate(&entry.author, width)),
        None => String::new(),
    }
}

pub fn target_summary(
    context: &Context,
    targets: &TargetSet,
    repo: &deplyd_core::git::Repo,
    web: &WebBase,
    pending: Option<&Pending>,
    show_skipped: bool,
) {
    let mark = terminal::glyphs();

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
            terminal::clean(&target.scope.join(", "))
        };
        println!(
            "  {BOLD}{}{BOLD:#}  {DIM}{scope}{DIM:#}",
            terminal::clean(&target.label)
        );

        verdict_line(target, repo, web, &mark);

        // Why it is uncertain comes first: it is the reason the line above said so.
        for (index, concern) in target.concerns.iter().enumerate() {
            let label = if index == 0 { "because" } else { "" };
            field_styled(
                label,
                &format!("run {} {}", concern.run_id, terminal::clean(&concern.state)),
                WARN,
            );
        }
        for (index, step) in target.failed_steps.iter().enumerate() {
            let label = if index == 0 { "because" } else { "" };
            field_styled(
                label,
                &format!("step failed: {}", terminal::clean(step)),
                WARN,
            );
        }
        if !target.sha_warning.is_empty() {
            field_styled("because", &terminal::clean(&target.sha_warning), WARN);
        }
        if let Some(stale) = &target.stale {
            field_styled("because", &terminal::clean(stale), WARN);
        }
        server_field(target.server.as_ref());

        let kind = if target.sha_source == ShaSource::Deployment {
            "deployment"
        } else {
            "run"
        };
        field(
            kind,
            &terminal::link(&target.run_id.to_string(), &target.run_url),
        );

        skipped_steps(&target.skipped, show_skipped);

        if let Some(pending) = pending {
            let list = pending.lists.get(target_index).and_then(Option::as_ref);
            pending_for_target(context, web, list, pending.page);
        }

        println!();
    }
}

/// The steps the run skipped, one per line, or only how many when there are many.
fn skipped_steps(skipped: &[String], show_all: bool) {
    if skipped.len() > SKIPPED_SHOWN && !show_all {
        let mark = terminal::glyphs();
        let summary = format!("{} steps  {}  --show-skipped", skipped.len(), mark.dot);
        field_styled("skipped", &summary, WARN);
        return;
    }
    for (index, step) in skipped.iter().enumerate() {
        let label = if index == 0 { "skipped" } else { "" };
        field_styled(label, &step_text(step), WARN);
    }
}

/// What the version endpoint said. A failed request is a note, not a warning.
fn server_field(server: Option<&ServerCommit>) {
    match server {
        Some(ServerCommit::Matches(commit)) => {
            field("server", &format!("runs {}", terminal::clean(commit)))
        }
        Some(ServerCommit::Differs(commit)) => field_styled(
            "because",
            &format!("the server runs {}", terminal::clean(commit)),
            WARN,
        ),
        Some(ServerCommit::Unreadable(why)) => field(
            "server",
            &format!("could not ask: {}", terminal::clean(why)),
        ),
        None => {}
    }
}

/// The verdict, the commit it is about, and what that commit was.
pub(crate) fn verdict_line(
    target: &Target,
    repo: &deplyd_core::git::Repo,
    web: &WebBase,
    mark: &terminal::Glyphs,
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
    let when = deplyd_core::change_lists::local_minute(&target.deployed_at).unwrap_or(committed);

    let linked = terminal::link(&short, &web.commit(&target.sha));
    let width = terminal::FIELD;

    // 2 indent + glyph + space + word column + space, then sha, date and subject.
    let used = 2 + 2 + width + 1 + short.len() + 2 + when.len() + 2;
    println!(
        "  {style}{glyph} {word:<width$}{style:#} {linked}  {DIM}{when}{DIM:#}  {}",
        terminal::fit(&subject, used)
    );
}

/// The commit as git describes it: short sha, minute-precision date, subject.
pub(crate) fn commit_parts(repo: &deplyd_core::git::Repo, sha: &str) -> (String, String, String) {
    let short: String = sha.chars().take(7).collect();
    let Ok(output) = repo.run(
        deplyd_core::gateway::read_only_git::Verb::Log,
        &[
            "-1",
            "--format=%h%x09%cd%x09%s",
            // See github_time_to_local_time.rs: every time deplyd prints is in the reader's zone,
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
        let mark = terminal::glyphs();
        field_styled(
            "",
            &format!("{} more  {}  --skip {last}", all.len() - last, mark.dot),
            DIM,
        );
    }
}

/// One row per change, the label on the first only.
pub(crate) fn entry_rows(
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
        let used = 4 + terminal::FIELD + 1 + id_width + 2 + who.chars().count();
        field_styled(
            label,
            &format!(
                "{linked}{:<pad$}  {who}{}",
                "",
                terminal::fit(&entry.title, used)
            ),
            style,
        );
    }
}

#[cfg(test)]
#[path = "print_target_blocks_tests.rs"]
mod tests;
