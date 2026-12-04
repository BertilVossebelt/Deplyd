//! Printing what one deploy run brought.

use crate::commands::status::author_width_for;
use crate::commands::status::commit_parts;
use crate::commands::status::entry_rows;
use crate::commands::status::verdict_line;
use crate::terminal::field;
use crate::terminal::field_styled;
use crate::terminal::{self, BOLD, DIM, WARN, WebBase};
use anstream::println;
use deplyd_core::change_lists::Entry;
use deplyd_core::command_context::Context;
use deplyd_core::targets::TargetSet;

/// What one run deployed to each target, and the changes it brought since the
/// deploy before it.
pub fn run(
    context: &Context,
    run: &deplyd_core::github::Run,
    deployed: &TargetSet,
    earlier: &TargetSet,
    lists: &[Option<Vec<Entry>>],
    repo: &deplyd_core::git::Repo,
    web: &WebBase,
) {
    let mark = terminal::glyphs();
    let linked_run = terminal::link(&format!("run {}", run.id), &run.html_url);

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
            terminal::clean(&target.scope.join(", "))
        };
        println!(
            "  {BOLD}{}{BOLD:#}  {DIM}{scope}{DIM:#}",
            terminal::clean(&target.label)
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
        let linked = terminal::link(&short, &web.commit(&previous.sha));
        let when =
            deplyd_core::change_lists::local_minute(&previous.deployed_at).unwrap_or_default();
        let used = 4 + terminal::FIELD + 1 + short.len() + 2 + when.len() + 2;
        field_styled(
            "before",
            &format!("{linked}  {when}  {}", terminal::fit(&subject, used)),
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

pub(crate) fn link_for(entry: &deplyd_core::change_lists::Entry, web: &WebBase) -> String {
    match entry.pull_request {
        Some(number) => terminal::link(&entry.id, &web.pull_request(number)),
        None => terminal::link(&entry.id, &web.commit(&entry.sha)),
    }
}
