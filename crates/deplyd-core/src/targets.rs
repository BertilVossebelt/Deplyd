//! Turning deploy runs into targets: one per deploy job, each with the commit it
//! checked out, what it skipped, and what it covers.

use std::collections::BTreeMap;

use crate::cache::Cache;
use crate::context::{Context, resolve_alias};
use crate::detect::token;
use crate::github::{GitHub, Job, Run};
use crate::repo::Repo;

/// Stop after this many runs in a row reveal no new target.
pub const BARREN_RUNS_BEFORE_STOPPING: usize = 3;

/// Carry no information. Stripped whole: as substrings they leave "build-and".
const LABEL_NOISE: &[&str] = &[
    "deploy",
    "deploys",
    "deployment",
    "deploying",
    "quick",
    "to",
    "and",
    "the",
    "job",
];

/// Where a target's commit came from, which decides how far to trust it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaSource {
    /// The run's own ref, nothing having overridden the checkout.
    RunRef,
    /// `actions/checkout` printed it in the job's log.
    RunLog,
    /// The log was gone or unusable, so this is what the deployment names.
    DeploymentRecord,
    /// A deployment made outside Actions, which names its commit itself.
    Deployment,
}

impl ShaSource {
    pub fn describe(self) -> &'static str {
        match self {
            ShaSource::RunRef => "the run's own ref",
            ShaSource::RunLog => "the run log",
            ShaSource::DeploymentRecord => "the deployment record",
            ShaSource::Deployment => "the deployment",
        }
    }
}

/// What a server's version endpoint said about the commit it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerCommit {
    Matches(String),
    Differs(String),
    /// The endpoint could not be reached, or named no commit. Says why.
    Unreadable(String),
}

#[derive(Debug, Clone)]
pub struct Concern {
    pub run_id: u64,
    pub state: String,
}

#[derive(Debug, Clone)]
pub struct Target {
    pub label: String,
    pub job: String,
    pub run_id: u64,
    pub run_url: String,
    pub run_started_at: String,
    /// When it finished deploying: the job's completion, its start if the run is
    /// still going, or the run's start. deplyd is asked when something went
    /// live, which the commit's own date does not answer.
    pub deployed_at: String,
    pub run_workflow_file: String,
    pub sha: String,
    /// False for a guess, or when two records disagree.
    pub sha_is_exact: bool,
    pub sha_source: ShaSource,
    pub sha_warning: String,
    /// The deployment record independently names the same commit.
    pub corroborated: bool,
    pub skipped: Vec<String>,
    /// Steps that failed in a job that still succeeded.
    pub failed_steps: Vec<String>,
    pub scope: Vec<String>,
    pub concerns: Vec<Concern>,
    /// What the server's version endpoint said, when one is set for this target.
    pub server: Option<ServerCommit>,
}

impl Target {
    /// Whether this target's reading is sound enough to gate on.
    pub fn uncertain(&self) -> bool {
        let server_differs = matches!(self.server, Some(ServerCommit::Differs(_)));
        !self.concerns.is_empty()
            || !self.sha_is_exact
            || !self.failed_steps.is_empty()
            || server_differs
    }

    /// The server runs the commit the GitHub evidence names.
    pub fn verified(&self) -> bool {
        matches!(self.server, Some(ServerCommit::Matches(_)))
    }

    pub fn state(&self) -> &'static str {
        if self.uncertain() {
            "uncertain"
        } else if self.verified() {
            "verified"
        } else {
            "deplyd"
        }
    }

    /// Whether any file is inside what this covers. No scope covers everything.
    pub fn covers(&self, files: &[String]) -> bool {
        if self.scope.is_empty() {
            return true;
        }
        files
            .iter()
            .any(|file| self.scope.iter().any(|scope| is_inside(file, scope)))
    }
}

/// A file in a scope directory, or the scope itself. `./api` from a
/// `working-directory` names the same place as git's `api`.
fn is_inside(file: &str, scope: &str) -> bool {
    let scope = scope.trim_start_matches("./").trim_end_matches('/');
    if scope.is_empty() || scope == "." {
        return true;
    }
    let Some(rest) = file.strip_prefix(scope) else {
        return false;
    };
    rest.is_empty() || rest.starts_with('/')
}

/// Targets in job order, plus what was passed over and why, so "nothing found"
/// is never a dead end.
pub struct TargetSet {
    pub targets: Vec<Target>,
    pub ignored_jobs: BTreeMap<String, String>,
    pub runs_examined: usize,
    pub runs_available: usize,
    pub stopped_early: bool,
    /// Targets seen skipped and not found deployed in any run read, so left out.
    pub missing: Vec<String>,
}

impl TargetSet {
    pub fn get(&self, label: &str) -> Option<&Target> {
        self.targets.iter().find(|target| target.label == label)
    }

    /// False when the column would say the same thing on every row.
    pub fn labels_are_informative(&self) -> bool {
        self.targets.len() >= 2 && self.targets.iter().any(|target| !target.scope.is_empty())
    }

    pub fn label_width(&self) -> usize {
        self.targets
            .iter()
            .map(|target| target.label.len())
            .max()
            .unwrap_or(0)
            .max(8)
    }
}

/// A job's name becomes its label, so `deploy-api` reports as `API`.
pub fn target_label(job_name: &str) -> String {
    let last = job_name.rsplit('/').next().unwrap_or(job_name).trim();

    // A matrix leg arrives as "deploy (api, eu-west-1)", and those values are what
    // tell the legs apart, so they belong in the label.
    let (name, values) = match (last.find('('), last.ends_with(')')) {
        (Some(open), true) => (&last[..open], &last[open + 1..last.len() - 1]),
        _ => (last, ""),
    };

    let parts: Vec<String> = [clean_label_part(name), clean_label_part(values)]
        .into_iter()
        .filter(|piece| !piece.is_empty())
        .collect();

    if parts.is_empty() {
        // An empty label matches every workflow when concerns are worked out.
        if last.trim().is_empty() {
            return "DEPLOY".to_string();
        }
        return last.to_uppercase();
    }
    parts.join("-").to_uppercase()
}

fn clean_label_part(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c == '_' || c == ',' || c == '-')
        .filter(|segment| !segment.is_empty())
        .filter(|segment| !LABEL_NOISE.contains(&segment.to_lowercase().as_str()))
        .collect::<Vec<_>>()
        .join("-")
}

/// Whether a job ships: it declares an environment, a step reaches users, or it
/// hands the work to another workflow. The last is the absence of evidence - a
/// job that only says `uses:` has no steps to read - and a target nobody wanted
/// costs less than dropping the one that mattered.
fn job_ships(facts: &crate::detect::JobFacts) -> bool {
    facts.deploys || facts.environment.is_some() || facts.calls_workflow.is_some()
}

/// Ignore words that matched a job name, by whole word: matching anywhere made
/// "deploy-latest" contain "test". The start of a longer word still counts, so
/// "prod" catches "production", and an entry of several words like "build-image"
/// matches those words in a row.
pub fn matched_ignore_words(name: &str, ignore_jobs: &[String]) -> Vec<String> {
    let words = crate::detect::segments(name);
    ignore_jobs
        .iter()
        .filter(|entry| contains_words_in_a_row(&words, &crate::detect::segments(entry)))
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

/// The commit a job checked out, read from its own log. `actions/checkout`
/// prints it alone on a line after the timestamp; anything looser is a guess.
pub struct ResolvedSha {
    pub sha: String,
    pub exact: bool,
    pub warning: String,
}

/// The one question resolving a commit asks of a repository. A trait so the logic
/// above can be tested without building real history.
pub trait CommitLookup {
    fn commit_exists(&self, sha: &str, allow_fetch: bool) -> bool;
}

impl CommitLookup for Repo {
    fn commit_exists(&self, sha: &str, allow_fetch: bool) -> bool {
        Repo::commit_exists(self, sha, allow_fetch)
    }
}

pub fn resolve_checkout_sha(log: &str, repo: &dyn CommitLookup) -> Option<ResolvedSha> {
    let mut bare: Vec<String> = Vec::new();

    for line in log.lines() {
        if line.contains("Download action repository") {
            continue;
        }
        let Some(candidate) = bare_sha_on_line(line) else {
            continue;
        };
        if repo.commit_exists(&candidate, true) && !bare.contains(&candidate) {
            bare.push(candidate);
        }
    }

    if let Some(first) = bare.first() {
        return Some(ResolvedSha {
            sha: first.clone(),
            exact: bare.len() == 1,
            warning: if bare.len() > 1 {
                format!(
                    "the job checked out {} different commits; using the first",
                    bare.len()
                )
            } else {
                String::new()
            },
        });
    }

    // Fall back to any commit named in the log, without fetching: pinned action
    // SHAs and cache keys are forty hex characters too.
    for line in log.lines() {
        if line.contains("Download action repository") {
            continue;
        }
        for candidate in hex_runs(line) {
            if repo.commit_exists(&candidate, false) {
                return Some(ResolvedSha {
                    sha: candidate,
                    exact: false,
                    warning:
                        "no checkout line found for this job; this commit was taken from elsewhere \
                         in the run log"
                            .into(),
                });
            }
        }
    }

    None
}

/// A line whose only content after the timestamp is a forty-character hex string.
fn bare_sha_on_line(line: &str) -> Option<String> {
    // GitHub prefixes "2026-09-25T10:11:12.1234567Z ". Anything before the Z is the
    // timestamp; what follows must be the sha alone.
    let after = match line.find('Z') {
        Some(at) => &line[at + 1..],
        None => line,
    };
    let candidate = after.trim().trim_matches('\'').trim_matches('"');
    is_sha(candidate).then(|| candidate.to_lowercase())
}

fn hex_runs(line: &str) -> Vec<String> {
    let characters: Vec<char> = line.chars().collect();
    let mut found = Vec::new();
    let mut start = 0usize;

    while start < characters.len() {
        if !characters[start].is_ascii_hexdigit() {
            start += 1;
            continue;
        }
        let mut end = start;
        while end < characters.len() && characters[end].is_ascii_hexdigit() {
            end += 1;
        }
        if end - start == 40 {
            found.push(
                characters[start..end]
                    .iter()
                    .collect::<String>()
                    .to_lowercase(),
            );
        }
        start = end;
    }
    found
}

fn is_sha(text: &str) -> bool {
    text.len() == 40 && text.chars().all(|c| c.is_ascii_hexdigit())
}

/// Builds the targets for a set of runs.
pub fn build(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    runs: &[Run],
    cache: &mut Cache,
    mut note: impl FnMut(&str),
) -> TargetSet {
    let successful: Vec<&Run> = runs.iter().filter(|run| run.succeeded()).collect();

    let mut targets: Vec<Target> = Vec::new();
    let mut ignored_jobs: BTreeMap<String, String> = BTreeMap::new();
    let mut barren = 0usize;
    let mut examined = 0usize;
    let mut stopped_early = false;
    // Targets seen skipped and not yet found deployed. The walk goes on for them.
    let mut missing: Vec<String> = Vec::new();

    // Independent, so they go together - but only for runs the walk will reach:
    // forty successful runs, and it stops after five.
    prefetch_wave(github, &successful, 0);

    // Then the logs, the large requests. Job names say which are needed first.
    let wanted = plan_log_fetches(context, github, &successful, cache);
    if !wanted.is_empty() {
        note(&format!("  reading {} job log(s)...", wanted.len()));
        github.prefetch_logs(&wanted);
    }

    let mut prefetched = crate::github::MAX_IN_FLIGHT.min(successful.len());

    for (index, run) in successful.iter().enumerate() {
        if index >= prefetched {
            prefetched = prefetch_wave(github, &successful, prefetched);
        }
        if !targets.is_empty() && missing.is_empty() && barren >= BARREN_RUNS_BEFORE_STOPPING {
            stopped_early = true;
            note(&format!(
                "  stopped after {examined} of {} successful run(s): the last {BARREN_RUNS_BEFORE_STOPPING} revealed no new target",
                successful.len()
            ));
            break;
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
                    missing.push(label);
                }
                match target_from_job(context, repo, github, run, &job, &targets, cache) {
                    Ok(Some(target)) => targets.push(target),
                    Ok(None) => {}
                    Err((name, why)) => {
                        ignored_jobs.insert(name, why);
                    }
                }
            }
        }
        missing.retain(|label| targets.iter().all(|target| target.label != *label));

        if targets.len() == before {
            barren += 1;
        } else {
            barren = 0;
        }
    }

    TargetSet {
        targets,
        ignored_jobs,
        runs_examined: examined,
        runs_available: successful.len(),
        stopped_early,
        missing,
    }
}

/// Asks for one wave of jobs lists, starting at `from`. A wave rather than all
/// of them: the walk stops as soon as a few runs in a row reveal nothing new.
fn prefetch_wave(github: &GitHub, successful: &[&Run], from: usize) -> usize {
    let end = (from + crate::github::MAX_IN_FLIGHT).min(successful.len());
    if from >= end {
        return from;
    }
    // A deployment made outside Actions has no jobs to ask for.
    let ids: Vec<u64> = successful[from..end]
        .iter()
        .filter(|run| !run.from_deployment)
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
    let mut barren = 0usize;
    let mut prefetched = crate::github::MAX_IN_FLIGHT.min(successful.len());

    for (index, run) in successful.iter().enumerate() {
        if !labels.is_empty() && missing.is_empty() && barren >= BARREN_RUNS_BEFORE_STOPPING {
            break;
        }
        // Past the wave already in hand, so ask for the next one rather than letting
        // each run fall back to a request of its own.
        if index >= prefetched {
            prefetched = prefetch_wave(github, successful, prefetched);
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

        if labels.len() == before {
            barren += 1;
        } else {
            barren = 0;
        }
    }

    wanted
}

type JobSkipped = (String, String);

/// Why a finished job is no target, from its name and its workflow alone. The walk
/// and the log plan both ask, so no log is read for a job the walk turns down.
fn reject_job(context: &Context, run: &Run, job: &Job) -> Result<(), JobSkipped> {
    let facts = context
        .facts
        .iter()
        .find(|fact| fact.file == run.workflow_file);
    let job_facts = facts.and_then(|fact| fact.job(&job.name));

    // One workflow can deploy to several environments in the same run.
    if !context.environment.is_empty()
        && let Some(declared) = job_facts.and_then(|facts| facts.environment.as_deref())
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
fn deployment_environment<'a>(declared: Option<&'a str>, chosen: &'a str) -> &'a str {
    match declared {
        Some(name) if !name.contains("${{") => name,
        _ => chosen,
    }
}

/// The label of a deployment's environment: "Production – opg-shop" is OPG-SHOP,
/// the part that names what was deployed. A name without such a part is the label.
pub fn deployment_label(environment: &str) -> String {
    let (_, project) = crate::context::split_deployment_environment(environment);
    target_label(project)
}

/// A target from a deployment made outside Actions. The deployment names its
/// commit itself, with no log or job to read it from.
fn target_from_deployment(context: &Context, run: &Run, known: &[Target]) -> Option<Target> {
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
        corroborated: false,
        skipped: Vec::new(),
        failed_steps: Vec::new(),
        concerns: Vec::new(),
        server: None,
    })
}

fn target_from_job(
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
    let job_facts = facts.and_then(|fact| fact.job(&job.name));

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
            }),
            None => github
                .job_log(job.id)
                .as_deref()
                .and_then(|text| resolve_checkout_sha(text, repo)),
        };

        match resolved {
            Some(found) => {
                sha_is_exact = found.exact;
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
        corroborated,
        skipped: job.skipped_steps(),
        failed_steps: job.failed_steps(),
        scope,
        concerns: Vec::new(),
        server: None,
    }))
}

/// Newer runs that did not complete, which may have changed part of the environment.
pub fn concerns_for(
    target: &Target,
    runs: &[Run],
    all_labels: &[String],
    github: &GitHub,
) -> Vec<Concern> {
    let target_token = token(&target.label);
    let other_tokens: Vec<String> = all_labels
        .iter()
        .filter(|label| *label != &target.label)
        .map(|label| token(label))
        .collect();

    let mut concerns: Vec<Concern> = Vec::new();

    for run in runs {
        if run.started_at() <= target.run_started_at.as_str() {
            continue;
        }

        let relevant = run.workflow_token.contains(&target_token)
            || run.workflow_file == target.run_workflow_file;
        if !relevant {
            // A workflow naming a different target is that target's problem. One
            // naming neither - a combined deploy - counts for both.
            let mentions_other = other_tokens
                .iter()
                .any(|other| !other.is_empty() && run.workflow_token.contains(other));
            if mentions_other {
                continue;
            }
        }

        if !run.completed() {
            // The API reports snake_case states; do not put those in front of a reader.
            concerns.push(Concern {
                run_id: run.id,
                state: run.status.replace('_', " "),
            });
        } else if run.conclusion.as_deref() == Some("failure") {
            concerns.push(Concern {
                run_id: run.id,
                state: "failed".into(),
            });
        } else if run.conclusion.as_deref() == Some("cancelled") && run_did_anything(run, github) {
            concerns.push(Concern {
                run_id: run.id,
                state: "cancelled part-way".into(),
            });
        }
    }

    concerns.sort_by_key(|concern| std::cmp::Reverse(concern.run_id));
    concerns.dedup_by_key(|concern| concern.run_id);
    concerns
}

/// A run cancelled in the queue deployed nothing. One whose jobs had started may have
/// published part of a deploy, which is worth flagging.
fn run_did_anything(run: &Run, github: &GitHub) -> bool {
    github
        .jobs(run.id)
        .iter()
        .any(|job| job.conclusion.as_deref() != Some("skipped") && job.started_at.is_some())
}

#[cfg(test)]
mod scope_tests {
    use super::{ShaSource, Target, deployment_environment};

    fn scoped(scope: &[&str]) -> Target {
        Target {
            label: "API".into(),
            job: "deploy-api".into(),
            run_id: 1,
            run_url: String::new(),
            run_started_at: String::new(),
            deployed_at: String::new(),
            run_workflow_file: String::new(),
            sha: String::new(),
            sha_is_exact: true,
            sha_source: ShaSource::RunRef,
            sha_warning: String::new(),
            corroborated: false,
            skipped: Vec::new(),
            failed_steps: Vec::new(),
            scope: scope.iter().map(|path| (*path).to_string()).collect(),
            concerns: Vec::new(),
            server: None,
        }
    }

    fn files(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| (*path).to_string()).collect()
    }

    #[test]
    fn a_scope_covers_its_own_directory_only() {
        let target = scoped(&["services/api"]);
        assert!(target.covers(&files(&["services/api/main.rs"])));
        assert!(target.covers(&files(&["services/api"])));
        assert!(!target.covers(&files(&["services/api-v2/main.rs"])));
        assert!(!target.covers(&files(&["services/apis.md"])));
    }

    #[test]
    fn a_scope_written_as_a_working_directory_matches_git_paths() {
        assert!(scoped(&["./api"]).covers(&files(&["api/x.rs"])));
        assert!(scoped(&["api/"]).covers(&files(&["api/x.rs"])));
        assert!(scoped(&["."]).covers(&files(&["anything.rs"])));
    }

    #[test]
    fn deployments_are_asked_for_under_the_declared_name() {
        assert_eq!(deployment_environment(Some("prod"), "production"), "prod");
        assert_eq!(
            deployment_environment(Some("${{ inputs.environment }}"), "production"),
            "production"
        );
        assert_eq!(deployment_environment(None, "production"), "production");
    }
}

#[cfg(test)]
mod deployment_label_tests {
    use super::deployment_label;

    #[test]
    fn a_deployment_is_labelled_by_what_it_deployed() {
        assert_eq!(deployment_label("Production \u{2013} opg-shop"), "OPG-SHOP");
        assert_eq!(deployment_label("staging - storefront"), "STOREFRONT");
        assert_eq!(deployment_label("production"), "PRODUCTION");
    }
}
