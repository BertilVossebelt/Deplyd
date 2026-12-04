//! `deplyd list runs`.

use super::print;
use crate::report_inputs;
use crate::terminal::Output;
use deplyd_core::command_context::Context;
use deplyd_core::git::Repo;
use deplyd_core::github::GitHub;
use std::process::ExitCode;

pub(crate) fn list_runs(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    output: &Output,
) -> ExitCode {
    let runs = report_inputs::collect_runs(context, github, output);
    if let Some(wait) = github.rate_limited() {
        report_inputs::stop_for_spent_allowance(wait);
    }
    print::runs(context, &runs, repo);
    ExitCode::SUCCESS
}
