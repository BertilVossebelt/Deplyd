//! Printing the deploy runs.

use crate::commands::status::commit_parts;
use crate::terminal::DATE_WIDTH;
use crate::terminal::{self, ACCENT, BAD, DIM, OK, WARN};
use anstream::println;
use deplyd_core::command_context::Context;

/// The recent deploy runs, newest first, with the ID that `status run` takes.
pub fn runs(context: &Context, runs: &[deplyd_core::github::Run], repo: &deplyd_core::git::Repo) {
    let mark = terminal::glyphs();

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
            let name = terminal::clean(&run.name);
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
        let linked = terminal::link(&id, &run.html_url);
        let padding = " ".repeat(id_width - id.len());
        let when = deplyd_core::change_lists::local_minute(run.started_at()).unwrap_or_default();
        let (short, _, subject) = commit_parts(repo, &run.head_sha);
        let used = 2 + id_width + 2 + DATE_WIDTH + 2 + 1 + 2 + title_width + 2 + short.len() + 2;
        println!(
            "  {linked}{padding}  {DIM}{when:<DATE_WIDTH$}{DIM:#}  {style}{glyph}{style:#}  {title:<title_width$}  {DIM}{short}  {}{DIM:#}",
            terminal::fit(&subject, used)
        );
    }

    println!();
    println!("{DIM}deplyd status run <id> shows what a run brought.{DIM:#}");
    println!();
}
