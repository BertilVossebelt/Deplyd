//! Collecting the deploy runs, and stopping when there is nothing to report on.

use crate::terminal;
use crate::terminal::Output;
use deplyd_core::command_context::Context;
use deplyd_core::github::GitHub;
use deplyd_core::targets::{self, TargetSet};

pub(crate) fn collect_runs(
    context: &Context,
    github: &GitHub,
    output: &Output,
) -> Vec<deplyd_core::github::Run> {
    let facts: Vec<_> = context.environment_facts().collect();

    // One request per workflow, all at once: they are unrelated, and waiting for
    // each in turn was latency spent for nothing.
    let requests: Vec<deplyd_core::github::WorkflowRequest> = facts
        .iter()
        .enumerate()
        .map(|(index, fact)| deplyd_core::github::WorkflowRequest {
            index,
            file: fact.file.clone(),
            look_back: context.look_back,
        })
        .collect();

    let mut runs = Vec::new();
    for (index, found) in github.runs_for_workflows(&requests) {
        let fact = facts[index];
        if found.is_empty() {
            output.note(&format!("  no runs read for {}", fact.file));
        }
        for mut run in found {
            run.workflow_file = fact.file.clone();
            run.workflow_token = fact.token.clone();
            run.needs_log = fact.needs_log();
            runs.push(run);
        }
    }

    runs.sort_by(|a, b| b.started_at().cmp(a.started_at()));
    runs.dedup_by_key(|run| run.id);
    runs = narrow_to_environment(context, github, output, runs);

    // Deployments made outside Actions name their environment themselves, so they
    // join after the narrowing.
    for environment in context.deployments_for_environment() {
        runs.extend(github.deployment_runs(&environment));
    }
    runs.sort_by(|a, b| b.started_at().cmp(a.started_at()));
    runs
}

/// The runs that deployed the chosen environment, when the workflows alone do not
/// say.
fn narrow_to_environment(
    context: &Context,
    github: &GitHub,
    output: &Output,
    runs: Vec<deplyd_core::github::Run>,
) -> Vec<deplyd_core::github::Run> {
    // The API does not expose dispatch inputs, but it does record a deployment per
    // environment linking back to the run that created it.
    if !runs.is_empty() && !context.environment.is_empty() && !context.narrowed_by_name {
        // GitHub files deployments under the declared names, like `prod`.
        let mut names = context.declared_environment_names();
        if names.is_empty() {
            names.push(context.environment.clone());
        }
        let matching: Vec<u64> = names
            .iter()
            .flat_map(|name| github.deployments(name))
            .collect();
        if matching.is_empty() {
            output.note(&format!(
                "  no deployment records for '{}'; showing runs from every environment",
                context.environment
            ));
        } else {
            let filtered: Vec<_> = runs
                .iter()
                .filter(|run| matching.contains(&run.id))
                .cloned()
                .collect();
            if filtered.is_empty() {
                output.note(&format!(
                    "  no runs matched the deployment records for '{}'; showing runs from every environment",
                    context.environment
                ));
            } else {
                output.note(&format!(
                    "  matched {} run(s) to '{}' via GitHub deployments",
                    filtered.len(),
                    context.environment
                ));
                return filtered;
            }
        }
    }

    runs
}

/// "Nothing found" is a dead end. An ignore word matching by accident is the usual
/// cause, so name the jobs that were passed over.
pub(crate) fn stop_for_no_targets(context: &Context, targets: &TargetSet, runs: usize) -> ! {
    // Nothing succeeded is a different answer from nothing was recognised, and
    // saying the second when the first is true sends people looking at job names.
    if targets.runs_available == 0 {
        let phrase = context.environment_phrase();
        if runs == 0 {
            terminal::stop(
                &format!("No {phrase}deploy runs found."),
                &[
                    "The workflows deplyd found have never run, or the runs are older than it looks back."
                        .into(),
                    "Run deplyd config to see which workflows it is looking at.".into(),
                ],
            );
        }
        terminal::stop(
            &format!("No successful {phrase}deploy runs found."),
            &[
                format!("{runs} run(s) were found, and none of them succeeded."),
                "deplyd reports what was deployed, so it has nothing to report yet.".into(),
            ],
        );
    }

    let mut hints = vec![
        format!(
            "Looked at the newest {} runs of each workflow, stopping after {} in a row revealed no new target.",
            context.look_back,
            targets::BARREN_RUNS_BEFORE_STOPPING
        ),
        "A target deployed less recently than that will not be found.".into(),
        "--look-back or lookBack in .deplyd.json reads further back.".into(),
    ];

    if !targets.ignored_jobs.is_empty() {
        hints.push("These jobs were skipped:".into());
        for (name, why) in &targets.ignored_jobs {
            hints.push(format!("  {name} - {why}"));
        }
        hints.push("Set ignoreJobs in .deplyd.json to change that list.".into());
    }

    terminal::stop(
        &format!(
            "No deploy jobs recognised in the recent {}runs.",
            context.environment_phrase()
        ),
        &hints,
    )
}
