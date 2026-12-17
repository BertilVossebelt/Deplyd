//! Turning one deploy job, or a deployment made outside Actions, into a target.

use crate::command_context::{Context, resolve_alias};
use crate::git::Repo;
use crate::github::Cache;
use crate::github::{GitHub, Job, Run};

use super::*;

/// Whether a job ships: it declares an environment, a step reaches users, or it
/// hands the work to another workflow. The last is the absence of evidence - a
/// job that only says `uses:` has no steps to read - and a target nobody wanted
/// costs less than dropping the one that mattered.
fn job_ships(facts: &crate::workflows::JobFacts) -> bool {
    facts.deploys || facts.environment.is_some() || facts.calls_workflow.is_some()
}

/// Ignore words that matched a job name, by whole word: matching anywhere made
/// "deploy-latest" contain "test". The start of a longer word still counts, so
/// "prod" catches "production", and an entry of several words like "build-image"
/// matches those words in a row.
pub fn matched_ignore_words(name: &str, ignore_jobs: &[String]) -> Vec<String> {
    let words = crate::workflows::segments(name);
    ignore_jobs
        .iter()
        .filter(|entry| contains_words_in_a_row(&words, &crate::workflows::segments(entry)))
        .cloned()
        .collect()
}

fn contains_words_in_a_row(words: &[String], entry_words: &[String]) -> bool {
    if entry_words.is_empty() {
        return false;
    }
    words.windows(entry_words.len()).any(|window| {
        window
            .iter()
            .zip(entry_words)
            .all(|(word, entry_word)| word.starts_with(entry_word.as_str()))
    })
}

type JobSkipped = (String, String);

/// Why a finished job is no target, from its name and its workflow alone. The walk
/// and the log plan both ask, so no log is read for a job the walk turns down.
pub(super) fn reject_job(context: &Context, run: &Run, job: &Job) -> Result<(), JobSkipped> {
    let facts = context
        .facts
        .iter()
        .find(|fact| fact.file == run.workflow_file);
    let job_facts = facts.and_then(|fact| fact.find_job_through_calls(&job.name, &context.facts));

    // One workflow can deploy to several environments in the same run.
    if !context.environment.is_empty()
        && let Some(declared) = job_facts.and_then(|facts| facts.environment.as_deref())
        && !declared.contains("${{")
        && resolve_alias(declared) != context.environment
    {
        return Err((
            job.name.clone(),
            format!("deploys to '{declared}', not {}", context.environment),
        ));
    }

    let matched = matched_ignore_words(&job.name, &context.ignore_jobs);
    if let Some(word) = matched.first() {
        return Err((job.name.clone(), format!("name contains '{word}'")));
    }

    // Being in a deploy workflow is not the same as deploying: a release workflow
    // decides, gates and builds first, and each of those jobs would report as a
    // target - dragging every verdict to NOT DEPLYD.
    //
    // Asked of the workflow first, so a file showing no evidence at all falls
    // back to the old rule rather than reporting no targets.
    let workflow_ships_somewhere = facts.is_some_and(|f| f.jobs.iter().any(job_ships));
    let named_by_hand = !matched_ignore_words(&job.name, &context.target_jobs).is_empty();
    if workflow_ships_somewhere && !named_by_hand && !job_facts.is_some_and(job_ships) {
        return Err((job.name.clone(), "nothing in it ships".into()));
    }

    // A skipped job ran no steps, so its steps say nothing about it.
    if !job.was_skipped() && job.steps.len() < 3 {
        return Err((job.name.clone(), "fewer than three steps".into()));
    }
    Ok(())
}

/// The name GitHub files the job's deployments under: the one it declares, since
/// the folded name finds nothing for `prod` or `production-api`. An expression
/// names nothing until it runs, so the chosen environment stands in for it.
pub(super) fn deployment_environment<'a>(declared: Option<&'a str>, chosen: &'a str) -> &'a str {
    match declared {
        Some(name) if !name.contains("${{") => name,
        _ => chosen,
    }
}

/// Turns `${{ inputs.environment }}/src/api` into `src/api`: the expression names
/// a checkout folder chosen at run time, and the rest is the path in the repo.
pub(super) fn strip_leading_expression(path: &str) -> String {
    if path.starts_with("${{")
        && let Some(end) = path.find("}}")
    {
        return path[end + 2..].trim_start_matches('/').to_string();
    }
    path.to_string()
}

/// A target from a deployment made outside Actions. The deployment names its
/// commit itself, with no log or job to read it from.
pub(super) fn target_from_deployment(
    context: &Context,
    run: &Run,
    known: &[Target],
) -> Option<Target> {
    let label = deployment_label(&run.name);
    if known.iter().any(|target| target.label == label) {
        return None;
    }

    Some(Target {
        scope: context.scope_override(&label).unwrap_or_default(),
        label,
        job: run.name.clone(),
        run_id: run.id,
        run_url: run.html_url.clone(),
        run_started_at: run.started_at().to_string(),
        deployed_at: run.updated_at.clone(),
        run_workflow_file: run.workflow_file.clone(),
        sha: run.head_sha.clone(),
        sha_is_exact: true,
        sha_source: ShaSource::Deployment,
        sha_warning: String::new(),
        sha_conflict: false,
        stale: None,
        corroborated: false,
        skipped: Vec::new(),
        failed_steps: Vec::new(),
        concerns: Vec::new(),
        server: None,
    })
}

pub(super) fn target_from_job(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    run: &Run,
    job: &Job,
    known: &[Target],
    cache: &mut Cache,
) -> Result<Option<Target>, JobSkipped> {
    if !job.succeeded() {
        return Ok(None);
    }
    reject_job(context, run, job)?;

    let facts = context
        .facts
        .iter()
        .find(|fact| fact.file == run.workflow_file);
    let job_facts = facts.and_then(|fact| fact.find_job_through_calls(&job.name, &context.facts));

    let label = target_label(&job.name);
    if known.iter().any(|target| target.label == label) {
        return Ok(None);
    }

    // Scope, from whichever source says it most directly.
    let mut scope: Vec<String> = job_facts
        .and_then(|facts| facts.working_directory.clone())
        .into_iter()
        .collect();

    // A job whose every step works in one directory covers it just as surely.
    if scope.is_empty()
        && let Some(facts) = job_facts
    {
        scope = facts.step_working_directories.clone();
    }

    // A calling job does its work over there, so the scope is described in that file.
    if scope.is_empty()
        && let Some(called) = job_facts.and_then(|facts| facts.calls_workflow.as_deref())
        && let Some(other) = context.facts.iter().find(|fact| fact.file == called)
    {
        scope = other.working_directories.clone();
        if scope.is_empty() {
            scope = other.trigger_paths.clone();
        }
    }

    // Last, the trigger filter. Only for a single-job workflow, since a filter
    // describes the file rather than one job.
    if scope.is_empty()
        && let Some(facts) = facts
        && !facts.trigger_paths.is_empty()
        && facts.jobs.len() == 1
    {
        scope = facts.trigger_paths.clone();
    }

    // A directory the run makes for itself is not a scope: `working-directory:
    // artifacts` is somewhere it downloads into, and taking that at face value
    // makes every change read as NOT COVERED.
    scope = scope
        .iter()
        .map(|path| strip_leading_expression(path))
        .filter(|path| !path.is_empty())
        .collect();
    scope.retain(|path| repo.holds_path(path));

    if let Some(from_override) = context.scope_override(&label) {
        scope = from_override;
    }

    let environment = deployment_environment(
        job_facts.and_then(|facts| facts.environment.as_deref()),
        &context.environment,
    );
    let mut sha_warning = String::new();
    let mut sha_is_exact = true;
    let mut sha_conflict = false;
    let mut sha_source = ShaSource::RunRef;
    let mut remembered_hit = false;
    let sha;

    if run.needs_log {
        // A completed run is frozen, so a remembered answer stands in for the log.
        // Still checked against this clone, which is a separate question.
        let remembered = cache
            .sha_for_job(job.id)
            .filter(|found| repo.commit_exists(&found.sha, false))
            .cloned();
        remembered_hit = remembered.is_some();

        let resolved = match remembered {
            Some(found) => Some(ResolvedSha {
                sha: found.sha,
                exact: true,
                warning: found.warning,
                conflict: false,
            }),
            None => github
                .job_log(job.id)
                .as_deref()
                .and_then(|text| resolve_checkout_sha(text, repo)),
        };

        match resolved {
            Some(found) => {
                sha_is_exact = found.exact;
                sha_conflict = found.conflict;
                sha_warning = found.warning;
                sha = found.sha;
                sha_source = ShaSource::RunLog;
            }
            None => {
                // The log is gone, or named nothing this clone has. GitHub keeps the
                // deployment record after it deletes the log.
                let fallback = github.deployment_sha(run.id, environment, true);
                match fallback {
                    Some(found) if repo.commit_exists(&found, true) => {
                        sha = found;
                        sha_is_exact = false;
                        sha_source = ShaSource::DeploymentRecord;
                        sha_warning = "the run log could not name the commit, so this is what the \
                             deployment was created for"
                            .into();
                    }
                    _ => {
                        let why = if github.job_log(job.id).is_none() {
                            format!(
                                "run {} has no readable log, and no deployment record names a \
                                 commit this clone has",
                                run.id
                            )
                        } else {
                            "no commit in the run log or the deployment record that exists in \
                             this clone; try fetching"
                                .into()
                        };
                        return Err((job.name.clone(), why));
                    }
                }
            }
        }
    } else {
        if !repo.commit_exists(&run.head_sha, true) {
            let short: String = run.head_sha.chars().take(9).collect();
            return Err((
                job.name.clone(),
                format!("commit {short} is not in this clone; try fetching"),
            ));
        }
        sha = run.head_sha.clone();
    }

    // A second opinion: free once the deployment walk has happened, worth paying for
    // when the commit is already a guess, never paid for just to agree.
    let mut corroborated = false;
    let worth_fetching = !sha_is_exact || sha_source == ShaSource::DeploymentRecord;
    if sha_source != ShaSource::DeploymentRecord
        && let Some(recorded) = github.deployment_sha(run.id, environment, worth_fetching)
    {
        if recorded == sha {
            corroborated = true;
        } else {
            // Two records disagreeing. Usually the branch moved mid-deploy, so
            // neither is wrong and the reader should decide rather than deplyd.
            sha_is_exact = false;
            sha_conflict = true;
            let short: String = recorded.chars().take(9).collect();
            sha_warning = format!(
                "the deployment record names {short} instead; the branch may have moved mid-deploy"
            );
        }
    }

    // Only an exact reading of a finished run is worth keeping: a guess could
    // read differently once the clone has more history.
    if sha_source == ShaSource::RunLog && !remembered_hit && sha_is_exact && run.completed() {
        cache.remember_sha(job.id, &sha, &sha_warning);
    }

    Ok(Some(Target {
        label,
        job: job.name.clone(),
        run_id: run.id,
        run_url: run.html_url.clone(),
        run_started_at: run.started_at().to_string(),
        deployed_at: job
            .completed_at
            .clone()
            .or_else(|| job.started_at.clone())
            .unwrap_or_else(|| run.started_at().to_string()),
        run_workflow_file: run.workflow_file.clone(),
        sha,
        sha_is_exact,
        sha_source,
        sha_warning,
        sha_conflict,
        stale: None,
        corroborated,
        skipped: job.skipped_steps(),
        failed_steps: job.failed_steps(),
        scope,
        concerns: Vec::new(),
        server: None,
    }))
}
