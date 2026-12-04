//! `deplyd watch pr` and `deplyd watch commit`: when the change waited for is live.

use crate::command_line;
use deplyd_core::command_context::Context;
use deplyd_core::git::Repo;
use deplyd_core::github::GitHub;
use deplyd_core::targets::{ServerCommit, TargetSet};
use deplyd_core::verdict;
use std::process::ExitCode;

/// The code `status` gives for the change being waited for, or 0 when the watch
/// waits for nothing in particular.
pub(crate) fn watch_exit_code(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    targets: &TargetSet,
    until: Option<&command_line::ChangeToCheck>,
) -> ExitCode {
    let Some(change) = until else {
        return ExitCode::SUCCESS;
    };
    let report = report_for(context, repo, github, targets, change);
    ExitCode::from(verdict::exit_code(report.status))
}

fn report_for(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    targets: &TargetSet,
    change: &command_line::ChangeToCheck,
) -> verdict::PullRequestReport {
    match change {
        command_line::ChangeToCheck::PullRequest(number) => {
            verdict::pull_request_report(context, repo, github, targets, *number)
        }
        command_line::ChangeToCheck::Commit(reference) => {
            verdict::commit_report(context, repo, targets, reference)
        }
    }
}

/// Whether the thing being waited for has happened, and what to say about it.
/// None means keep watching; saying it is the caller's job.
pub(crate) fn watch_reached(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    targets: &TargetSet,
    until: Option<&command_line::ChangeToCheck>,
) -> Option<(ExitCode, &'static str)> {
    let report = report_for(context, repo, github, targets, until?);

    // A server still on the old commit is a restart in progress, so wait for it.
    let server_behind = report.targets.iter().any(|entry| {
        let server = targets
            .get(&entry.label)
            .and_then(|target| target.server.as_ref());
        matches!(server, Some(ServerCommit::Differs(_)))
    });

    // No commit at all means no such change, which no later look can find.
    let not_found = report.status == verdict::Status::Unknown && report.commit.is_empty();

    match report.status {
        verdict::Status::Deplyd | verdict::Status::Likely if server_behind => None,
        verdict::Status::Verified | verdict::Status::Deplyd | verdict::Status::Likely => Some((
            ExitCode::from(verdict::exit_code(report.status)),
            "what you were waiting for is live",
        )),
        // A pull request that cannot ever go live is not something to wait out.
        verdict::Status::NotCovered => Some((
            ExitCode::from(verdict::exit_code(report.status)),
            "there is nothing here to wait for",
        )),
        // The state reads MERGED once merged, so CLOSED means closed without merging.
        verdict::Status::NotDeplyd if report.state == "CLOSED" => Some((
            ExitCode::from(verdict::exit_code(report.status)),
            "the pull request was closed without merging",
        )),
        verdict::Status::Unknown if not_found => Some((
            ExitCode::from(verdict::exit_code(report.status)),
            "there is nothing here to wait for",
        )),
        _ => None,
    }
}
