//! The walk over the deploy runs that finds each target's newest deploy.

use std::collections::BTreeMap;

use crate::command_context::Context;
use crate::git::Repo;
use crate::github::Cache;
use crate::github::{GitHub, Run};

use super::*;

/// Stop reading a workflow after this many of its runs in a row reveal no new target.
pub const BARREN_RUNS_BEFORE_STOPPING: usize = 3;

/// Builds the targets for a set of runs.
pub fn build(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    runs: &[Run],
    cache: &mut Cache,
    mut note: impl FnMut(&str),
) -> TargetSet {
    let mut successful: Vec<&Run> = runs.iter().filter(|run| run.succeeded()).collect();
    // Two deploys can overlap, and the one that finished last is what runs now.
    successful.sort_by(|a, b| b.finished_at().cmp(a.finished_at()));

    let mut targets: Vec<Target> = Vec::new();
    let mut ignored_jobs: BTreeMap<String, String> = BTreeMap::new();
    let mut walk = Walk::new(&successful);
    let mut examined = 0usize;
    // Targets whose newest run could not be read, with that run and why.
    let mut unreadable: Vec<(String, u64, String)> = Vec::new();
    let mut stopped_early = false;
    // Targets seen skipped and not yet found deployed. The walk goes on for them.
    let mut missing: Vec<String> = Vec::new();

    // Independent, so they go together - but only for runs the walk will reach:
    // forty successful runs, and it stops after five.
    prefetch_wave(github, &successful, 0, &walk, &missing);

    // Then the logs, the large requests. Job names say which are needed first.
    let wanted = plan_log_fetches(context, github, &successful, cache);
    if !wanted.is_empty() {
        note(&format!("  reading {} job log(s)...", wanted.len()));
        github.prefetch_logs(&wanted);
    }

    let mut prefetched = crate::github::MAX_IN_FLIGHT.min(successful.len());

    for (index, run) in successful.iter().enumerate() {
        let found_any = !targets.is_empty();
        if walk.is_finished(found_any, &missing) {
            stopped_early = true;
            note(&format!(
                "  stopped after {examined} of {} successful run(s): the last {BARREN_RUNS_BEFORE_STOPPING} of each workflow revealed no new target",
                successful.len()
            ));
            break;
        }
        if walk.is_done(run, found_any, &missing) {
            continue;
        }
        if index >= prefetched {
            prefetched = prefetch_wave(github, &successful, prefetched, &walk, &missing);
        }
        examined += 1;
        let before = targets.len();

        if run.from_deployment {
            if let Some(target) = target_from_deployment(context, run, &targets) {
                targets.push(target);
            }
        } else {
            for job in github.jobs(run.id) {
                let label = target_label(&job.name);
                if job.was_skipped()
                    && reject_job(context, run, &job).is_ok()
                    && !missing.contains(&label)
                {
                    missing.push(label.clone());
                }
                match target_from_job(context, repo, github, run, &job, &targets, cache) {
                    Ok(Some(mut target)) => {
                        if let Some((_, unread, _)) =
                            unreadable.iter().find(|(seen, _, _)| *seen == label)
                        {
                            let message = format!(
                                "run {unread} could not be read, so this is run {}",
                                target.run_id
                            );
                            target.stale = Some(message);
                        }
                        targets.push(target);
                    }
                    Ok(None) => {}
                    Err((name, why)) => {
                        // A job that ships but could not be read leaves its target to an
                        // older run, which the walk goes on to look for.
                        let ships = reject_job(context, run, &job).is_ok();
                        if ships && !unreadable.iter().any(|(seen, _, _)| *seen == label) {
                            unreadable.push((label.clone(), run.id, why.clone()));
                        }
                        if ships && !missing.contains(&label) {
                            missing.push(label);
                        }
                        ignored_jobs.insert(name, why);
                    }
                }
            }
        }
        missing.retain(|label| targets.iter().all(|target| target.label != *label));
        walk.record(run, targets.len() > before);
    }

    // No run of these could be read, which says nothing about whether they deployed.
    let unread: BTreeMap<String, String> = unreadable
        .into_iter()
        .filter(|(label, _, _)| missing.contains(label))
        .map(|(label, _, why)| (label, why))
        .collect();
    missing.retain(|label| !unread.contains_key(label));

    TargetSet {
        targets,
        ignored_jobs,
        runs_examined: examined,
        runs_available: successful.len(),
        stopped_early,
        missing,
        unreadable: unread,
    }
}

/// Where the walk stands in each workflow's runs. Counted per workflow, so a
/// workflow that deploys often cannot end the walk before one that deploys rarely
/// is read.
struct Walk {
    barren: BTreeMap<String, usize>,
}

impl Walk {
    fn new(successful: &[&Run]) -> Self {
        let barren = successful
            .iter()
            .map(|run| (workflow_key(run), 0))
            .collect();
        Self { barren }
    }

    /// Whether the walk can skip the rest of this run's workflow.
    fn is_done(&self, run: &Run, found_any: bool, missing: &[String]) -> bool {
        let barren = self.barren.get(&workflow_key(run)).copied().unwrap_or(0);
        found_any && missing.is_empty() && barren >= BARREN_RUNS_BEFORE_STOPPING
    }

    /// Whether every workflow is done, so the walk can stop.
    fn is_finished(&self, found_any: bool, missing: &[String]) -> bool {
        let all_barren = self
            .barren
            .values()
            .all(|barren| *barren >= BARREN_RUNS_BEFORE_STOPPING);
        found_any && missing.is_empty() && all_barren
    }

    fn record(&mut self, run: &Run, revealed_target: bool) {
        let barren = self.barren.entry(workflow_key(run)).or_insert(0);
        if revealed_target {
            *barren = 0;
        } else {
            *barren += 1;
        }
    }
}

/// A deployment made outside Actions has no workflow file, so its environment
/// stands in for one.
fn workflow_key(run: &Run) -> String {
    if run.from_deployment {
        return format!("deployment:{}", run.name);
    }
    run.workflow_file.clone()
}

/// Asks for one wave of jobs lists, starting at `from`. A wave rather than all
/// of them: the walk stops reading a workflow as soon as a few of its runs in a
/// row reveal nothing new.
fn prefetch_wave(
    github: &GitHub,
    successful: &[&Run],
    from: usize,
    walk: &Walk,
    missing: &[String],
) -> usize {
    let end = (from + crate::github::MAX_IN_FLIGHT).min(successful.len());
    if from >= end {
        return from;
    }
    // A deployment made outside Actions has no jobs to ask for.
    let ids: Vec<u64> = successful[from..end]
        .iter()
        .filter(|run| !run.from_deployment)
        .filter(|run| !walk.is_done(run, true, missing))
        .map(|run| run.id)
        .collect();
    github.prefetch_jobs(&ids);
    end
}

/// The job logs the walk below will ask for. A dry run of the same loop: a run
/// reveals a new target by its job names, so no logs are needed to plan them.
fn plan_log_fetches(
    context: &Context,
    github: &GitHub,
    successful: &[&Run],
    cache: &Cache,
) -> Vec<u64> {
    let mut wanted = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    let mut walk = Walk::new(successful);
    let mut prefetched = crate::github::MAX_IN_FLIGHT.min(successful.len());

    for (index, run) in successful.iter().enumerate() {
        let found_any = !labels.is_empty();
        if walk.is_finished(found_any, &missing) {
            break;
        }
        if walk.is_done(run, found_any, &missing) {
            continue;
        }
        // Past the wave already in hand, so ask for the next one rather than letting
        // each run fall back to a request of its own.
        if index >= prefetched {
            prefetched = prefetch_wave(github, successful, prefetched, &walk, &missing);
        }
        let before = labels.len();

        if run.from_deployment {
            let label = deployment_label(&run.name);
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
        let jobs = if run.from_deployment {
            Vec::new()
        } else {
            github.jobs(run.id)
        };

        for job in jobs {
            let label = target_label(&job.name);
            if job.was_skipped()
                && reject_job(context, run, &job).is_ok()
                && !missing.contains(&label)
            {
                missing.push(label.clone());
            }
            if !job.succeeded() || reject_job(context, run, &job).is_err() {
                continue;
            }

            if labels.contains(&label) {
                continue;
            }
            labels.push(label);

            // A completed run's log is settled, so a remembered answer needs no
            // request at all.
            if run.needs_log && cache.sha_for_job(job.id).is_none() {
                wanted.push(job.id);
            }
        }
        missing.retain(|label| !labels.contains(label));
        walk.record(run, labels.len() > before);
    }

    wanted
}
