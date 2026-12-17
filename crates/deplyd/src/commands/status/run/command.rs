//! `deplyd status run`: what one deploy run brought.

use super::print;
use crate::report_inputs;
use crate::terminal;
use crate::terminal::Output;
use crate::terminal::WebBase;
use deplyd_core::command_context::Context;
use deplyd_core::git::Repo;
use deplyd_core::github::GitHub;
use deplyd_core::targets::{self, TargetSet};
use deplyd_core::verdict;
use std::collections::BTreeMap;
use std::process::ExitCode;

pub(crate) fn report_run(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    cache: &mut deplyd_core::github::Cache,
    web: &WebBase,
    output: &Output,
    run_id: u64,
) -> ExitCode {
    let runs = report_inputs::collect_runs(context, github, output);
    if let Some(wait) = github.rate_limited() {
        report_inputs::stop_for_spent_allowance(wait);
    }

    let Some(position) = runs.iter().position(|run| run.id == run_id) else {
        let message = format!(
            "Run {run_id} is not among the recent {}deploys.",
            context.environment_phrase()
        );
        let reach = format!(
            "deplyd reads the last {} runs of each deploy workflow.",
            context.look_back
        );
        terminal::stop(
            &message,
            &[
                reach,
                "If it deployed another environment, name it with -E.".into(),
                "If it is older, read further back with --look-back or lookBack in .deplyd.json."
                    .into(),
            ],
        );
    };
    let run = &runs[position];
    if !run.succeeded() {
        let message =
            format!("Run {run_id} did not succeed, so deplyd does not read it as a deploy.");
        terminal::stop(&message, &[]);
    }

    if matches!(repo.fetch_once(), Ok(true)) {
        output.note("  fetching: so the commits in the run are here...");
    }
    let note = |line: &str| output.note(line);
    let remembered = BTreeMap::new();
    let (deployed, earlier, lists) = changes_of_run(
        context,
        repo,
        github,
        cache,
        &runs,
        position,
        None,
        &remembered,
        note,
    );
    if let Some(wait) = github.rate_limited() {
        report_inputs::stop_for_spent_allowance(wait);
    }
    if deployed.targets.is_empty() {
        let message = format!("Run {run_id} deployed no target deplyd recognises.");
        terminal::stop(&message, &["deplyd config shows which jobs count.".into()]);
    }

    if !output.json {
        print::run(context, run, &deployed, &earlier, &lists, repo, web);
        return ExitCode::SUCCESS;
    }

    let targets_json = run_targets_json(repo, web, &deployed, &earlier, &remembered, &lists);
    terminal::print_json(&verdict::RunJson {
        run_id,
        environment: context.environment.clone(),
        targets: targets_json,
    });
    ExitCode::SUCCESS
}

/// What one run brought to each target it deployed: the changes since that
/// target's deploy before it, by `author`, or by everyone when None. Without a
/// deploy before it among `runs`, the changes since the target's commit in
/// `remembered` count. A list is None where neither knows a commit before it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn changes_of_run(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    cache: &mut deplyd_core::github::Cache,
    runs: &[deplyd_core::github::Run],
    position: usize,
    author: Option<&str>,
    remembered: &BTreeMap<String, String>,
    note: impl Fn(&str),
) -> (
    TargetSet,
    TargetSet,
    Vec<Option<Vec<deplyd_core::change_lists::Entry>>>,
) {
    // The run itself, then the runs before it for what each target ran until then.
    let run = &runs[position];
    let deployed = targets::build(
        context,
        repo,
        github,
        std::slice::from_ref(run),
        cache,
        &note,
    );
    let earlier = targets::build(context, repo, github, &runs[position + 1..], cache, &note);
    cache.save();

    let sync_branches = context.sync_branches();
    let mut lists: Vec<Option<Vec<deplyd_core::change_lists::Entry>>> = Vec::new();
    for target in &deployed.targets {
        let Some(previous) = previous_commit(target, &earlier, remembered) else {
            lists.push(None);
            continue;
        };
        let mut entries =
            deplyd_core::change_lists::deployed_since(repo, &previous, target, author);
        if context.group_merged_commits() {
            entries = deplyd_core::change_lists::group_deployed(
                entries,
                repo,
                &previous,
                target,
                sync_branches,
                github,
                cache,
            );
        }
        let entries = deplyd_core::change_lists::hide_sync_pull_requests(
            entries,
            sync_branches,
            github,
            cache,
        );
        lists.push(Some(entries));
    }
    (deployed, earlier, lists)
}

/// Turns what a run brought into the shape `status run --json` and hooks share.
pub(crate) fn run_targets_json(
    repo: &Repo,
    web: &WebBase,
    deployed: &TargetSet,
    earlier: &TargetSet,
    remembered: &BTreeMap<String, String>,
    lists: &[Option<Vec<deplyd_core::change_lists::Entry>>],
) -> Vec<verdict::RunTargetJson> {
    let mut targets_json = Vec::new();
    for (target, list) in deployed.targets.iter().zip(lists) {
        let previous = earlier.get(&target.label);
        let reverted = deplyd_core::git::reverted_commits(repo, &target.sha);
        let changes = list.as_ref().map(|entries| {
            entries
                .iter()
                .map(|entry| verdict::ChangeReport {
                    label: entry.label.clone(),
                    author: entry.author.clone(),
                    id: entry.id.clone(),
                    title: entry.title.clone(),
                    commit: entry.sha.clone(),
                    url: change_url(web, entry),
                    reverted: deplyd_core::git::was_reverted(&entry.sha, &reverted),
                })
                .collect()
        });
        targets_json.push(verdict::RunTargetJson {
            label: target.label.clone(),
            commit: target.sha.clone(),
            state: target.state().to_string(),
            previous_commit: previous_commit(target, earlier, remembered),
            previous_run_id: previous.map(|previous| previous.run_id),
            changes,
        });
    }
    targets_json
}

/// The commit a target ran before this deploy: from the deploy before it, or else
/// from `remembered`.
fn previous_commit(
    target: &targets::Target,
    earlier: &TargetSet,
    remembered: &BTreeMap<String, String>,
) -> Option<String> {
    let mut previous = earlier
        .get(&target.label)
        .map(|previous| previous.sha.clone());
    if previous.is_none() {
        previous = remembered.get(&target.label).cloned();
    }
    previous
}

/// The pull request a change came in with, or its commit when there is none.
pub(crate) fn change_url(web: &WebBase, entry: &deplyd_core::change_lists::Entry) -> String {
    match entry.pull_request {
        Some(number) => web.pull_request(number),
        None => web.commit(&entry.sha),
    }
}
