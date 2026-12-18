//! `deplyd status pr` and `deplyd status commit`: the verdict on one change.

use super::print;
use crate::command_line;
use crate::commands::status;
use crate::report_inputs;
use crate::terminal;
use crate::terminal::WebBase;
use deplyd_core::command_context::Context;
use deplyd_core::git::Repo;
use deplyd_core::github::GitHub;
use deplyd_core::targets::{self, TargetSet};
use deplyd_core::verdict;
use std::process::ExitCode;

/// `status pr` and `status commit`: the verdict on one change, printed or as JSON.
#[allow(clippy::too_many_arguments)]
pub(crate) fn report_change(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    cache: &mut deplyd_core::github::Cache,
    web: &WebBase,
    options: &command_line::Options,
    (runs, targets): (&[deplyd_core::github::Run], &TargetSet),
    change: &command_line::ChangeToCheck,
) -> ExitCode {
    let mut report = match &change {
        command_line::ChangeToCheck::Commit(reference) => {
            verdict::commit_report(context, repo, targets, reference)
        }
        command_line::ChangeToCheck::PullRequest(number) => {
            verdict::pull_request_report(context, repo, github, targets, *number)
        }
    };
    mark_rolled_back_targets(context, repo, github, cache, (runs, targets), &mut report);

    if options.json {
        let document = verdict::PullRequestJson {
            change: report.clone(),
            targets: verdict::target_reports(context, targets),
        };
        terminal::print_json(&document);
    } else {
        status::target_summary(context, targets, repo, web, None, options.show_skipped);
        print::change(targets, &report, web);
    }

    ExitCode::from(verdict::exit_code(report.status))
}

/// Notes, for each target without the change, if the deploy before it had it.
fn mark_rolled_back_targets(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    cache: &mut deplyd_core::github::Cache,
    (runs, targets): (&[deplyd_core::github::Run], &TargetSet),
    report: &mut verdict::PullRequestReport,
) {
    // Targets deployed by the same run share what came before it.
    let mut earlier_by_position: std::collections::HashMap<usize, TargetSet> =
        std::collections::HashMap::new();
    for entry in &mut report.targets {
        let not_live = matches!(
            entry.status,
            verdict::Status::NotDeplyd | verdict::Status::Unlikely
        );
        if !not_live {
            continue;
        }
        let Some(target) = targets.get(&entry.label) else {
            continue;
        };
        let Some(position) = runs.iter().position(|run| run.id == target.run_id) else {
            continue;
        };
        let earlier = earlier_by_position.entry(position).or_insert_with(|| {
            targets::build(context, repo, github, &runs[position + 1..], cache, |_| {})
        });
        let Some(previous) = earlier.get(&entry.label) else {
            continue;
        };
        if !repo.is_ancestor(&report.commit, &previous.sha) {
            continue;
        }
        let short: String = previous.sha.chars().take(7).collect();
        let message = format!("was live in {short}, deployed by run {}", previous.run_id);
        entry.reasons.push(message);
        entry.was_live = Some(verdict::WasLiveReport {
            run_id: previous.run_id,
            run_url: previous.run_url.clone(),
            commit: previous.sha.clone(),
            deployed_at: previous.deployed_at.clone(),
        });
    }
    cache.save();
    if let Some(wait) = github.rate_limited() {
        report_inputs::stop_for_spent_allowance(wait);
    }
}
