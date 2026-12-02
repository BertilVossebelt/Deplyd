//! Targets and verdicts, end to end against a real repository and a stubbed GitHub.
//!
//! Resolving what a run deployed, deciding whether a change is in it, and the
//! cross-check between log and deployment record. Only the network is stubbed.

mod support;

use deplyd_core::context::Context;
use deplyd_core::github::{DEFAULT_LOOK_BACK, GitHub, WorkflowRequest};
use deplyd_core::repo::Repo;
use deplyd_core::report::{Entry, hide_sync_pull_requests};
use deplyd_core::settings::Settings;
use deplyd_core::targets::{self, ShaSource};
use deplyd_core::verdict::{self, Status, TargetStatus};

use support::{
    INPUT_REF_WORKFLOW, PLAIN_WORKFLOW, Sandbox, StubGitHub, StubJob, StubRun, TempCache,
};

struct World {
    sandbox: Sandbox,
    repo: Repo,
}

impl World {
    fn new(label: &str, workflow: &str) -> Self {
        let sandbox = Sandbox::new(label);
        sandbox.workflow("deploy-production.yml", workflow);
        sandbox.commit("services/api/start.txt", "one", "first");
        sandbox.set_origin("acme/widgets");
        let repo = Repo::discover(&sandbox.path()).expect("a repository");
        Self { sandbox, repo }
    }

    fn context(&self, environment: &str) -> Context {
        let mut context = Context::build(
            self.repo.root(),
            Some("Ada Lovelace".to_string()),
            Settings::default(),
        )
        .expect("workflows should be readable");
        context
            .select_environment(environment)
            .expect("environment should resolve");
        context
    }
}

fn build_targets(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    runs: &[deplyd_core::github::Run],
) -> targets::TargetSet {
    targets::build(
        context,
        repo,
        github,
        runs,
        &mut deplyd_core::cache::Cache::disabled(),
        |_| {},
    )
}

fn runs_for(github: &GitHub, file: &str, needs_log: bool) -> Vec<deplyd_core::github::Run> {
    let mut runs = github
        .runs_for_workflow(file, DEFAULT_LOOK_BACK)
        .expect("runs");
    for run in &mut runs {
        run.workflow_file = file.to_string();
        run.workflow_token = "deployproduction".into();
        run.needs_log = needs_log;
    }
    runs
}

#[test]
fn a_listing_that_was_refused_is_not_an_empty_repository() {
    // The stub answers 404 for a workflow nobody set up: an error handed on as
    // an empty list. A watcher that took it for the truth would find the whole
    // repository new on its next look.
    let stub = StubGitHub::new().runs(
        "deploy-production.yml",
        &[StubRun::success(
            100,
            "2026-01-02T00:00:00Z",
            &"a".repeat(40),
        )],
    );
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());

    let found = github.runs_for_workflows(&[
        WorkflowRequest {
            index: 0,
            file: "deploy-production.yml".into(),
            look_back: DEFAULT_LOOK_BACK,
        },
        WorkflowRequest {
            index: 1,
            file: "deploy-staging.yml".into(),
            look_back: DEFAULT_LOOK_BACK,
        },
    ]);

    assert_eq!(found[0].1.len(), 1);
    assert!(
        found[1].1.is_empty(),
        "the caller still gets a list to work with"
    );
    assert!(
        github.missed_a_read(),
        "but the look is known to be incomplete"
    );
    assert!(
        !github.missed_a_read(),
        "cleared as it answers, so one failure cannot silence every look after it"
    );
}

#[test]
fn a_listing_that_answered_is_not_a_missed_read() {
    let stub = StubGitHub::new().runs(
        "deploy-production.yml",
        &[StubRun::success(
            100,
            "2026-01-02T00:00:00Z",
            &"a".repeat(40),
        )],
    );
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());

    github.runs_for_workflows(&[WorkflowRequest {
        index: 0,
        file: "deploy-production.yml".into(),
        look_back: DEFAULT_LOOK_BACK,
    }]);

    assert!(!github.missed_a_read());
}

#[test]
fn jobs_that_could_not_be_reached_are_a_missed_read() {
    let stub = StubGitHub::new().unreachable("jobs:100");
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());

    assert!(github.jobs(100).is_empty());
    assert!(github.missed_a_read());
}

#[test]
fn jobs_that_do_not_parse_are_a_missed_read() {
    let stub = StubGitHub::new().garbled("jobs:100");
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());

    assert!(github.jobs(100).is_empty());
    assert!(github.missed_a_read());
}

#[test]
fn a_run_with_more_jobs_than_one_page_is_read_to_the_last_page() {
    // A matrix can give a run more jobs than GitHub puts on one page. The deploy
    // job on the second page must not be missed.
    let first_page: Vec<StubJob> = (1..=100).map(|id| StubJob::deploy(id, "test")).collect();
    let second_page = [StubJob::deploy(101, "deploy-api")];
    let stub = StubGitHub::new()
        .jobs_page(100, 1, &first_page, 101)
        .jobs_page(100, 2, &second_page, 101);
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());

    let jobs = github.jobs(100);

    assert_eq!(jobs.len(), 101);
    assert!(jobs.iter().any(|job| job.name == "deploy-api"));
    assert!(!github.missed_a_read());
}

#[test]
fn a_log_github_no_longer_has_is_an_answer_not_a_missed_read() {
    let github = GitHub::new(Box::new(StubGitHub::new()), "acme".into(), "widgets".into());

    assert!(github.job_log(7).is_none());
    assert!(!github.missed_a_read());
}

#[test]
fn a_deployment_whose_statuses_could_not_be_reached_is_left_out_not_queued() {
    let stub = StubGitHub::new()
        .deployments("production", &[(5, &"a".repeat(40))])
        .unreachable("statuses:5");
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());

    assert!(github.deployment_runs("production").is_empty());
    assert!(github.missed_a_read());
}

#[test]
fn a_plain_workflow_deploys_the_runs_own_commit() {
    let world = World::new("plain", PLAIN_WORKFLOW);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(100, "2026-01-02T00:00:00Z", &deployed)],
        )
        .jobs(100, &[StubJob::deploy(900, "deploy-api")]);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    assert_eq!(set.targets.len(), 1, "one deploy job, one target");
    let target = &set.targets[0];
    assert_eq!(target.label, "API");
    assert_eq!(target.sha, deployed);
    assert_eq!(target.sha_source, ShaSource::RunRef);
    assert!(target.sha_is_exact);
    assert_eq!(target.scope, vec!["services/api"]);
    assert!(!target.uncertain());
}

#[test]
fn a_branch_input_workflow_takes_the_commit_from_the_job_log() {
    let world = World::new("input-ref", INPUT_REF_WORKFLOW);
    let older = world.sandbox.head();
    world
        .sandbox
        .commit("services/api/later.txt", "two", "second");
    let newest = world.sandbox.head();

    // The run was triggered on the newest commit, but the checkout took the older
    // one. Only the log says so, which is the whole reason this path exists.
    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(101, "2026-01-02T00:00:00Z", &newest)],
        )
        .jobs(101, &[StubJob::deploy(901, "deploy-api")])
        .log(
            901,
            &["Syncing repository: acme/widgets", &older, "Deploying"],
        );

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", true);
    let temp = TempCache::new("input-ref");
    let mut cache = temp.open();
    let set = targets::build(&context, &world.repo, &github, &runs, &mut cache, |_| {});

    let target = &set.targets[0];
    assert_eq!(target.sha, older, "the log wins over the run's own ref");
    assert_eq!(target.sha_source, ShaSource::RunLog);
    assert!(target.sha_is_exact, "one checkout line is exact");
    assert_eq!(
        cache.len(),
        1,
        "an exact reading of a finished run is remembered"
    );
}

#[test]
fn a_log_that_names_no_known_commit_falls_back_to_the_deployment_record() {
    let world = World::new("fallback", INPUT_REF_WORKFLOW);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(
                102,
                "2026-01-02T00:00:00Z",
                &"f".repeat(40),
            )],
        )
        .jobs(102, &[StubJob::deploy(902, "deploy-api")])
        .log(902, &["Syncing repository", "nothing useful here"])
        .deployments("production", &[(7, &deployed)])
        .deployment_statuses(7, 102);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", true);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let target = &set.targets[0];
    assert_eq!(target.sha, deployed);
    assert_eq!(target.sha_source, ShaSource::DeploymentRecord);
    assert!(
        !target.sha_is_exact,
        "a commit from the record rather than the checkout is not exact"
    );
    assert!(target.uncertain());
}

#[test]
fn a_deployment_record_naming_the_same_commit_is_reported_as_corroboration() {
    let world = World::new("agree", INPUT_REF_WORKFLOW);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(103, "2026-01-02T00:00:00Z", &deployed)],
        )
        .jobs(103, &[StubJob::deploy(903, "deploy-api")])
        .log(903, &[&deployed])
        .deployments("production", &[(8, &deployed)])
        .deployment_statuses(8, 103);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    // The walk happens because an environment had to be matched, so the record is
    // already in hand and costs nothing to compare against.
    let _ = github.deployments("production");
    let runs = runs_for(&github, "deploy-production.yml", true);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let target = &set.targets[0];
    assert!(target.corroborated, "two records agreeing should say so");
    assert!(target.sha_is_exact);
    assert!(!target.uncertain());
}

#[test]
fn two_records_disagreeing_drops_the_certainty_rather_than_picking_a_winner() {
    let world = World::new("disagree", INPUT_REF_WORKFLOW);
    let checked_out = world.sandbox.head();
    let recorded = world
        .sandbox
        .commit("services/api/other.txt", "x", "moved on");

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(104, "2026-01-02T00:00:00Z", &checked_out)],
        )
        .jobs(104, &[StubJob::deploy(904, "deploy-api")])
        .log(904, &[&checked_out])
        .deployments("production", &[(9, &recorded)])
        .deployment_statuses(9, 104);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let _ = github.deployments("production");
    let runs = runs_for(&github, "deploy-production.yml", true);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let target = &set.targets[0];
    assert_eq!(
        target.sha, checked_out,
        "the checkout is still what is reported"
    );
    assert!(!target.sha_is_exact, "but the disagreement is surfaced");
    assert!(!target.corroborated);
    assert!(
        target.sha_warning.contains("deployment record names"),
        "the reader should be told what the other record said: {}",
        target.sha_warning
    );
}

#[test]
fn plumbing_jobs_and_short_jobs_are_not_targets() {
    let world = World::new("plumbing", PLAIN_WORKFLOW);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(105, "2026-01-02T00:00:00Z", &deployed)],
        )
        .jobs(
            105,
            &[
                StubJob::deploy(905, "notify-slack"),
                StubJob::deploy(906, "deploy-api"),
                StubJob::deploy(907, "tiny").with_steps(vec![("only", "success")]),
                StubJob::deploy(908, "deploy-web").concluded("failure"),
            ],
        );

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let labels: Vec<&str> = set.targets.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels, vec!["API"], "only the real deploy job");

    assert!(set.ignored_jobs.contains_key("notify-slack"));
    // This workflow has evidence - deploy-api declares an environment - so the
    // gate a job fails first is now the evidence one, not the step count.
    assert!(
        set.ignored_jobs["tiny"].contains("ships"),
        "got: {}",
        set.ignored_jobs["tiny"]
    );
    // A failed job is not a target and is not an explained skip either: it simply did
    // not deploy.
    assert!(!set.ignored_jobs.contains_key("deploy-web"));
}

#[test]
fn skipped_steps_are_recorded_on_the_target() {
    let world = World::new("skipped", PLAIN_WORKFLOW);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(106, "2026-01-02T00:00:00Z", &deployed)],
        )
        .jobs(
            106,
            &[StubJob::deploy(909, "deploy-api").with_steps(vec![
                ("Checkout", "success"),
                ("Build bundle", "skipped"),
                ("Publish", "success"),
                ("Warm cache", "skipped"),
            ])],
        );

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    assert_eq!(
        set.targets[0].skipped,
        vec!["Build bundle", "Warm cache"],
        "skipped steps are named, because changes to them are not live"
    );
}

#[test]
fn a_failed_step_in_a_job_that_succeeded_makes_the_target_uncertain() {
    let world = World::new("failed-step", PLAIN_WORKFLOW);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(107, "2026-01-02T00:00:00Z", &deployed)],
        )
        .jobs(
            107,
            &[StubJob::deploy(910, "deploy-api").with_steps(vec![
                ("Checkout", "success"),
                ("Migrate", "failure"),
                ("Publish", "success"),
            ])],
        );

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let target = &set.targets[0];
    assert_eq!(target.failed_steps, vec!["Migrate"]);
    assert_eq!(
        target.state(),
        "uncertain",
        "still a target, not undeployed"
    );
}

#[test]
fn a_newer_failed_run_makes_the_target_uncertain() {
    let world = World::new("concerns", PLAIN_WORKFLOW);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[
                StubRun::with(200, "2026-01-03T00:00:00Z", "completed", "failure"),
                StubRun::success(107, "2026-01-02T00:00:00Z", &deployed),
            ],
        )
        .jobs(107, &[StubJob::deploy(910, "deploy-api")]);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let mut set = build_targets(&context, &world.repo, &github, &runs);

    let labels: Vec<String> = set.targets.iter().map(|t| t.label.clone()).collect();
    set.targets[0].concerns = targets::concerns_for(&set.targets[0], &runs, &labels, &github);

    assert_eq!(set.targets[0].concerns.len(), 1);
    assert_eq!(set.targets[0].concerns[0].run_id, 200);
    assert_eq!(set.targets[0].concerns[0].state, "failed");
    assert!(set.targets[0].uncertain());
}

#[test]
fn an_older_failed_run_is_not_a_concern() {
    let world = World::new("older-failure", PLAIN_WORKFLOW);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[
                StubRun::success(108, "2026-01-02T00:00:00Z", &deployed),
                StubRun::with(50, "2026-01-01T00:00:00Z", "completed", "failure"),
            ],
        )
        .jobs(108, &[StubJob::deploy(911, "deploy-api")]);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);
    let labels: Vec<String> = set.targets.iter().map(|t| t.label.clone()).collect();

    let concerns = targets::concerns_for(&set.targets[0], &runs, &labels, &github);
    assert!(
        concerns.is_empty(),
        "what happened before the deploy says nothing about it"
    );
}

// ---------------------------------------------------------------------------------
// Verdicts
// ---------------------------------------------------------------------------------

fn merged_pr(number: u32, title: &str, sha: &str) -> String {
    format!(
        "{{\"number\":{number},\"title\":\"{title}\",\"state\":\"closed\",\
          \"merged_at\":\"2026-01-02T00:00:00Z\",\"merge_commit_sha\":\"{sha}\",\
          \"head\":{{\"ref\":\"feature/thing\"}}}}"
    )
}

/// A world whose deploy is at `deployed`, with one target covering services/api.
fn deployed_world(label: &str) -> (World, GitHub, Context, targets::TargetSet, String) {
    let world = World::new(label, PLAIN_WORKFLOW);
    let change = world.sandbox.commit(
        "services/api/feature.txt",
        "new",
        "feat: add a thing (#412)",
    );
    let deployed = world.sandbox.empty_commit("Merge pull request #413");

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(300, "2026-01-05T00:00:00Z", &deployed)],
        )
        .jobs(300, &[StubJob::deploy(950, "deploy-api")])
        .pull_request(412, &merged_pr(412, "feat: add a thing", &change));

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);
    (world, github, context, set, change)
}

#[test]
fn a_merged_change_inside_the_deployed_commit_is_live() {
    let (world, github, context, set, _) = deployed_world("live");
    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 412);

    assert_eq!(report.status, Status::Deplyd);
    assert!(!report.uncertain);
    assert_eq!(report.targets.len(), 1);
    assert_eq!(report.targets[0].status, TargetStatus::Deplyd);
    assert_eq!(verdict::exit_code(report.status, report.uncertain), 1);
}

#[test]
fn a_change_after_the_deploy_is_not_live() {
    let world = World::new("not-live", PLAIN_WORKFLOW);
    let deployed = world.sandbox.head();
    let later = world
        .sandbox
        .commit("services/api/later.txt", "later", "feat: later (#500)");

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(301, "2026-01-05T00:00:00Z", &deployed)],
        )
        .jobs(301, &[StubJob::deploy(951, "deploy-api")])
        .pull_request(500, &merged_pr(500, "feat: later", &later));

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 500);
    assert_eq!(report.status, Status::NotDeplyd);
    assert_eq!(verdict::exit_code(report.status, report.uncertain), 3);
}

#[test]
fn a_change_that_shipped_and_was_undone_is_reverted_not_live() {
    let world = World::new("reverted", PLAIN_WORKFLOW);
    let change = world
        .sandbox
        .commit("services/api/thing.txt", "new", "feat: a thing (#600)");
    world.sandbox.revert(&change);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(302, "2026-01-05T00:00:00Z", &deployed)],
        )
        .jobs(302, &[StubJob::deploy(952, "deploy-api")])
        .pull_request(600, &merged_pr(600, "feat: a thing", &change));

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 600);
    assert_eq!(
        report.status,
        Status::Reverted,
        "ancestry alone would have called this live"
    );
    assert!(
        !report.targets[0].reverts.is_empty(),
        "and it names the revert"
    );
    assert_eq!(verdict::exit_code(report.status, report.uncertain), 4);
}

#[test]
fn a_revert_that_was_itself_reverted_leaves_the_change_live() {
    let world = World::new("reverted-twice", PLAIN_WORKFLOW);
    let change = world
        .sandbox
        .commit("services/api/thing.txt", "new", "feat: a thing (#601)");
    let revert = world.sandbox.revert(&change);
    world.sandbox.revert(&revert);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(303, "2026-01-05T00:00:00Z", &deployed)],
        )
        .jobs(303, &[StubJob::deploy(953, "deploy-api")])
        .pull_request(601, &merged_pr(601, "feat: a thing", &change));

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 601);
    assert_eq!(
        report.status,
        Status::Deplyd,
        "the second revert put it back"
    );
    assert!(report.targets[0].reverts.is_empty());

    let reverted = deplyd_core::history::reverted_commits(&world.repo, &deployed);
    assert_eq!(reverted, vec![revert], "only the revert is still undone");
}

#[test]
fn a_deployed_commit_git_cannot_read_makes_the_verdict_uncertain() {
    let world = World::new("deployed-unreadable", PLAIN_WORKFLOW);
    let change = world
        .sandbox
        .commit("services/api/thing.txt", "new", "feat: a thing (#602)");
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(304, "2026-01-05T00:00:00Z", &deployed)],
        )
        .jobs(304, &[StubJob::deploy(954, "deploy-api")])
        .pull_request(602, &merged_pr(602, "feat: a thing", &change));

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let mut set = build_targets(&context, &world.repo, &github, &runs);
    // A sha git does not have makes every read of the deploy fail.
    set.targets[0].sha = "0".repeat(40);

    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 602);
    assert_eq!(report.status, Status::NotDeplyd);
    assert!(
        report.targets[0].uncertain,
        "git failing is not 'not deployed'"
    );
}

#[test]
fn git_failing_to_answer_is_told_apart_from_no() {
    let world = World::new("ancestor-failed", PLAIN_WORKFLOW);
    let first = world.sandbox.head();
    let later = world.sandbox.commit("README.md", "one", "Update README");
    let unknown = "0".repeat(40);

    assert!(!world.repo.is_ancestor(&later, &first));
    assert!(!world.repo.missed_a_read(), "a real no");

    assert!(!world.repo.is_ancestor(&later, &unknown));
    assert!(world.repo.missed_a_read(), "git failing");

    assert_eq!(world.repo.commit_files(&unknown), None);
    assert!(
        world.repo.missed_a_read(),
        "no files read is not 'no files'"
    );

    let empty = world.sandbox.empty_commit("chore: nothing");
    assert_eq!(world.repo.commit_files(&empty), Some(Vec::new()));
    assert!(!world.repo.missed_a_read());
}

#[test]
fn an_open_pull_request_is_not_merged() {
    let world = World::new("open", PLAIN_WORKFLOW);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(303, "2026-01-05T00:00:00Z", &deployed)],
        )
        .jobs(303, &[StubJob::deploy(953, "deploy-api")])
        .pull_request(
            700,
            "{\"number\":700,\"title\":\"wip\",\"state\":\"open\",\"merged_at\":null,\
              \"merge_commit_sha\":null,\"head\":{\"ref\":\"feature/wip\"}}",
        );

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 700);
    assert_eq!(report.status, Status::NotMerged);
    assert_eq!(report.state, "OPEN");
    assert_eq!(verdict::exit_code(report.status, report.uncertain), 5);
}

#[test]
fn a_pull_request_nobody_can_see_is_not_found() {
    let (world, github, context, set, _) = deployed_world("missing");
    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 9999);

    assert_eq!(report.status, Status::NotFound);
    assert_eq!(verdict::exit_code(report.status, report.uncertain), 6);
    assert!(
        !world.repo.missed_a_read(),
        "git answered: none has the number"
    );
}

#[test]
fn a_change_outside_every_scope_is_not_covered() {
    let world = World::new("not-covered", PLAIN_WORKFLOW);
    let elsewhere = world
        .sandbox
        .commit("docs/readme.md", "words", "docs: tidy (#800)");
    let deployed = world.sandbox.empty_commit("deploy");

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(304, "2026-01-05T00:00:00Z", &deployed)],
        )
        .jobs(304, &[StubJob::deploy(954, "deploy-api")])
        .pull_request(800, &merged_pr(800, "docs: tidy", &elsewhere));

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 800);
    assert_eq!(
        report.status,
        Status::NotCovered,
        "the target covers services/api and this touched docs"
    );
    assert!(
        report.files.iter().any(|f| f.contains("docs/")),
        "and the files are kept so the report can show what was compared"
    );
    assert_eq!(verdict::exit_code(report.status, report.uncertain), 3);
}

#[test]
fn a_live_change_on_an_uncertain_target_exits_seven_not_one() {
    // The verdict has not changed; the evidence for it is weaker and says so.
    let (world, github, context, mut set, _) = deployed_world("uncertain");
    set.targets[0].concerns.push(deplyd_core::targets::Concern {
        run_id: 999,
        state: "failed".into(),
    });

    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 412);
    assert_eq!(report.status, Status::Deplyd);
    assert!(report.uncertain);
    assert_eq!(
        verdict::exit_code(report.status, report.uncertain),
        7,
        "a gate must never be told shipped on evidence deplyd has questioned"
    );
}

// ---------------------------------------------------------------------------------
// What is remembered between runs
// ---------------------------------------------------------------------------------

#[test]
fn a_remembered_commit_means_the_log_is_not_asked_for_again() {
    let world = World::new("cache-hit", INPUT_REF_WORKFLOW);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(400, "2026-01-02T00:00:00Z", &deployed)],
        )
        .jobs(400, &[StubJob::deploy(970, "deploy-api")])
        .log(970, &[&deployed]);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", true);

    let temp = TempCache::new("hit");

    // First time: nothing remembered, so the log is read and the answer kept.
    let mut cache = temp.open();
    let first = targets::build(&context, &world.repo, &github, &runs, &mut cache, |_| {});
    cache.save();
    assert_eq!(first.targets[0].sha, deployed);
    assert_eq!(cache.len(), 1, "the resolution should have been kept");

    // Second time, with a GitHub that would refuse to serve the log at all.
    let forgetful = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(400, "2026-01-02T00:00:00Z", &deployed)],
        )
        .jobs(400, &[StubJob::deploy(970, "deploy-api")]);

    let github = GitHub::new(Box::new(forgetful), "acme".into(), "widgets".into());
    let runs = runs_for(&github, "deploy-production.yml", true);
    let mut cache = temp.open();
    assert_eq!(cache.len(), 1, "it should have survived the write");

    let second = targets::build(&context, &world.repo, &github, &runs, &mut cache, |_| {});
    assert_eq!(
        second.targets[0].sha, deployed,
        "the remembered answer should stand in for the log"
    );
    assert_eq!(second.targets[0].sha_source, ShaSource::RunLog);
    assert!(second.targets[0].sha_is_exact);
}

#[test]
fn a_commit_no_longer_in_the_clone_is_not_trusted_from_the_cache() {
    // The cache says what the run did, not what this clone has. A remembered commit
    // that is missing locally has to be resolved again rather than reported.
    let world = World::new("cache-missing", INPUT_REF_WORKFLOW);
    let deployed = world.sandbox.head();

    let temp = TempCache::new("missing");

    let mut cache = temp.open();
    cache.remember_sha(971, &"b".repeat(40), "");
    cache.save();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(401, "2026-01-02T00:00:00Z", &deployed)],
        )
        .jobs(401, &[StubJob::deploy(971, "deploy-api")])
        .log(971, &[&deployed]);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", true);
    let mut cache = temp.open();

    let set = targets::build(&context, &world.repo, &github, &runs, &mut cache, |_| {});
    assert_eq!(
        set.targets[0].sha, deployed,
        "it should fall back to reading the log"
    );
}

#[test]
fn a_run_still_in_flight_is_never_remembered() {
    let world = World::new("cache-in-flight", INPUT_REF_WORKFLOW);
    let deployed = world.sandbox.head();

    let mut run = StubRun::success(402, "2026-01-02T00:00:00Z", &deployed);
    run.status = "in_progress";

    let stub = StubGitHub::new()
        .runs("deploy-production.yml", &[run])
        .jobs(402, &[StubJob::deploy(972, "deploy-api")])
        .log(972, &[&deployed]);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", true);

    let temp = TempCache::new("inflight");
    let mut cache = temp.open();

    let _ = targets::build(&context, &world.repo, &github, &runs, &mut cache, |_| {});
    assert!(
        cache.is_empty(),
        "only a finished run is settled enough to remember"
    );
}

// ---------------------------------------------------------------------------------
// Asking about a commit rather than a pull request
// ---------------------------------------------------------------------------------

#[test]
fn a_commit_inside_the_deploy_is_deployd() {
    let (world, _github, context, set, change) = deployed_world("commit-live");
    let report = verdict::commit_report(&context, &world.repo, &set, &change);

    assert_eq!(report.status, Status::Deplyd);
    assert_eq!(
        report.change,
        deplyd_core::verdict::Change::Commit {
            sha: change.clone()
        },
        "a commit is reported as a commit, not as a pull request"
    );
    assert_eq!(
        report.number, 0,
        "there is no pull request number to invent"
    );
    assert_eq!(verdict::exit_code(report.status, report.uncertain), 1);
}

#[test]
fn a_commit_after_the_deploy_is_not_deployd() {
    let world = World::new("commit-not-live", PLAIN_WORKFLOW);
    let deployed = world.sandbox.head();
    let later = world
        .sandbox
        .commit("services/api/later.txt", "l", "later work");

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(600, "2026-01-05T00:00:00Z", &deployed)],
        )
        .jobs(600, &[StubJob::deploy(980, "deploy-api")]);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let report = verdict::commit_report(&context, &world.repo, &set, &later);
    assert_eq!(report.status, Status::NotDeplyd);
    assert_eq!(verdict::exit_code(report.status, report.uncertain), 3);
}

#[test]
fn a_commit_can_be_named_any_way_git_accepts() {
    let (world, _github, context, set, change) = deployed_world("commit-refs");
    let short: String = change.chars().take(8).collect();

    for reference in [change.as_str(), short.as_str()] {
        let report = verdict::commit_report(&context, &world.repo, &set, reference);
        assert_eq!(
            report.commit, change,
            "{reference} should resolve to the full sha"
        );
        assert_eq!(report.status, Status::Deplyd);
    }
}

#[test]
fn a_commit_this_clone_does_not_have_is_not_found() {
    let (world, _github, context, set, _) = deployed_world("commit-missing");
    let report = verdict::commit_report(&context, &world.repo, &set, &"e".repeat(40));

    assert_eq!(report.status, Status::NotFound);
    assert!(report.commit.is_empty());
}

#[test]
fn a_commit_outside_every_scope_is_not_covered() {
    let world = World::new("commit-not-covered", PLAIN_WORKFLOW);
    let elsewhere = world.sandbox.commit("docs/x.md", "words", "docs only");
    let deployed = world.sandbox.empty_commit("deploy");

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(601, "2026-01-05T00:00:00Z", &deployed)],
        )
        .jobs(601, &[StubJob::deploy(981, "deploy-api")]);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let report = verdict::commit_report(&context, &world.repo, &set, &elsewhere);
    assert_eq!(report.status, Status::NotCovered);
}

/// A workflow with no job declaring an environment and no step running anything
/// recognisable. Shipping happens, but by a route no list can know.
const UNRECOGNISABLE_WORKFLOW: &str = "name: Deploy production
on:
  push:
    branches: [main]
jobs:
  api:
    runs-on: ubuntu-latest
    defaults:
      run:
        working-directory: services/api
    steps:
      - uses: actions/checkout@v4
      - name: Build
        run: echo build
      - name: Ship it
        run: ./bespoke-deploy.sh --now
";

#[test]
fn a_workflow_that_shows_no_evidence_still_reports_something() {
    // Nothing here ships by a route deplyd can recognise, so there is nothing to
    // be strict with. Guessing beats reporting a repository with no targets.
    let world = World::new("no-evidence", UNRECOGNISABLE_WORKFLOW);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(110, "2026-01-02T00:00:00Z", &deployed)],
        )
        .jobs(
            110,
            &[
                StubJob::deploy(910, "api"),
                StubJob::deploy(911, "tiny").with_steps(vec![("only", "success")]),
            ],
        );

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let labels: Vec<&str> = set.targets.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels, vec!["API"], "the fallback still finds the real one");

    // And with no evidence to go on, the older rules are what is left.
    assert!(
        set.ignored_jobs["tiny"].contains("three steps"),
        "got: {}",
        set.ignored_jobs["tiny"]
    );
}

#[test]
fn target_jobs_puts_back_a_job_detection_will_not_credit() {
    // The escape hatch that lets detection be strict at all: a bespoke release
    // workflow costs one line of config.
    let world = World::new("insisted", PLAIN_WORKFLOW);
    let deployed = world.sandbox.head();

    std::fs::write(
        world.sandbox.path().join(".deplyd.json"),
        r#"{ "targetJobs": ["smoke"] }"#,
    )
    .expect("write");

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(120, "2026-01-02T00:00:00Z", &deployed)],
        )
        .jobs(
            120,
            &[
                StubJob::deploy(920, "deploy-api"),
                StubJob::deploy(921, "smoke-production"),
            ],
        );

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let labels: Vec<&str> = set.targets.iter().map(|t| t.label.as_str()).collect();
    assert!(
        labels.contains(&"SMOKE-PRODUCTION"),
        "the named job should be a target despite showing nothing: {labels:?}"
    );
}

/// One job that plainly ships, and one that hands the work to another workflow.
const MIXED_WORKFLOW: &str = "name: Deploy production
on:
  push:
    branches: [main]
jobs:
  deploy-api:
    runs-on: ubuntu-latest
    environment:
      name: production
    steps:
      - uses: actions/checkout@v4
      - name: Build
        run: echo build
      - name: Ship
        run: echo ship
  deploy-web:
    uses: acme/shared/.github/workflows/deploy.yml@main
    secrets: inherit
";

#[test]
fn a_job_handing_off_to_another_workflow_keeps_the_benefit_of_the_doubt() {
    // Its steps live in a file deplyd cannot see, so there is no evidence to
    // hold against it. Dropping it would lose the real deploy.
    let world = World::new("handoff", MIXED_WORKFLOW);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(130, "2026-01-02T00:00:00Z", &deployed)],
        )
        .jobs(
            130,
            &[
                StubJob::deploy(930, "deploy-api"),
                StubJob::deploy(931, "deploy-web"),
            ],
        );

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let mut labels: Vec<&str> = set.targets.iter().map(|t| t.label.as_str()).collect();
    labels.sort_unstable();
    assert_eq!(
        labels,
        vec!["API", "WEB"],
        "the handed-off job is a target too, skipped: {:?}",
        set.ignored_jobs
    );
}

/// Five runs, newest first: the first four deploy WEB and skip API, the fifth
/// deploys API. `skip_api` false gives four runs that deploy both instead.
fn web_runs_then_api(world: &World, skip_api: bool) -> targets::TargetSet {
    let deployed = world.sandbox.head();
    let created = [
        "2026-01-09T00:00:00Z",
        "2026-01-08T00:00:00Z",
        "2026-01-07T00:00:00Z",
        "2026-01-06T00:00:00Z",
        "2026-01-05T00:00:00Z",
    ];
    let runs: Vec<StubRun> = (0..5)
        .map(|index| StubRun::success(150 + index as u64, created[index], &deployed))
        .collect();

    let mut stub = StubGitHub::new().runs("deploy-production.yml", &runs);
    for index in 0..4u64 {
        let api = StubJob::deploy(961 + index * 2, "deploy-api");
        let api = if skip_api {
            api.concluded("skipped").with_steps(Vec::new())
        } else {
            api
        };
        stub = stub.jobs(
            150 + index,
            &[StubJob::deploy(960 + index * 2, "deploy-web"), api],
        );
    }
    stub = stub.jobs(154, &[StubJob::deploy(990, "deploy-api")]);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    build_targets(&context, &world.repo, &github, &runs)
}

#[test]
fn a_target_skipped_in_the_newest_runs_is_found_further_back() {
    let world = World::new("skipped-further-back", MIXED_WORKFLOW);
    let set = web_runs_then_api(&world, true);

    let mut labels: Vec<&str> = set.targets.iter().map(|t| t.label.as_str()).collect();
    labels.sort_unstable();
    assert_eq!(labels, vec!["API", "WEB"]);
    assert_eq!(
        set.targets[1].run_id, 154,
        "API last deployed in the fifth run"
    );
    assert!(set.missing.is_empty());
}

#[test]
fn a_target_skipped_in_every_run_is_named_as_missing() {
    let world = World::new("skipped-everywhere", MIXED_WORKFLOW);
    let deployed = world.sandbox.head();
    let api = StubJob::deploy(971, "deploy-api")
        .concluded("skipped")
        .with_steps(Vec::new());

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(170, "2026-01-02T00:00:00Z", &deployed)],
        )
        .jobs(170, &[StubJob::deploy(970, "deploy-web"), api]);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    assert_eq!(set.missing, vec!["API".to_string()]);
}

#[test]
fn the_walk_still_stops_when_no_target_is_missing() {
    let world = World::new("nothing-missing", MIXED_WORKFLOW);
    let set = web_runs_then_api(&world, false);

    assert!(set.stopped_early);
    assert_eq!(
        set.runs_examined, 4,
        "one run with both, then three with nothing new"
    );
}

#[test]
fn a_target_reports_when_it_deployed_not_when_the_code_was_written() {
    // The commit could be weeks old and shipped this morning. Deplyd is asked
    // the second thing, so the job's own finish time is what it keeps.
    let world = World::new("deployed-at", PLAIN_WORKFLOW);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(140, "2026-03-01T09:00:00Z", &deployed)],
        )
        .jobs(
            140,
            &[StubJob::deploy(940, "deploy-api").finished_at("2026-03-01T09:11:22Z")],
        );

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let target = set.targets.first().expect("one target");
    assert_eq!(
        target.deployed_at, "2026-03-01T09:11:22Z",
        "the job's finish, not the run's start"
    );
}

#[test]
fn a_target_still_in_flight_falls_back_to_when_it_began() {
    // No finish yet. Its start beats the run's creation, which may be minutes
    // earlier and several jobs back.
    let world = World::new("still-going", PLAIN_WORKFLOW);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(150, "2026-03-01T09:00:00Z", &deployed)],
        )
        .jobs(150, &[StubJob::deploy(950, "deploy-api")]);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let target = set.targets.first().expect("one target");
    assert_eq!(
        target.deployed_at, "2026-01-01T00:00:00Z",
        "the stub job's started_at, not the run's created_at"
    );
}

// ---------------------------------------------------------------------------------
// Sync pull requests
// ---------------------------------------------------------------------------------

fn pr_from(number: u32, branch: &str) -> String {
    format!(
        "{{\"number\":{number},\"title\":\"sync\",\"state\":\"closed\",\
          \"merged_at\":\"2026-01-02T00:00:00Z\",\"head\":{{\"ref\":\"{branch}\"}}}}"
    )
}

fn entry(id: &str, pull_request: Option<u32>) -> Entry {
    Entry {
        when: 0,
        author: "Ada Lovelace".into(),
        date: "2026-01-02 00:00".into(),
        label: "API".into(),
        sha: id.into(),
        id: id.into(),
        pull_request,
        title: "a change".into(),
    }
}

fn ids(entries: &[Entry]) -> Vec<&str> {
    entries.iter().map(|entry| entry.id.as_str()).collect()
}

#[test]
fn a_pull_request_from_a_sync_branch_is_hidden_and_remembered() {
    let stub = StubGitHub::new()
        .pull_request(1, &pr_from(1, "main"))
        .pull_request(2, &pr_from(2, "feature/thing"));
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let entries = vec![
        entry("PR #1", Some(1)),
        entry("PR #2", Some(2)),
        entry("PR #3", Some(3)),
        entry("a1b2c3d", None),
    ];
    let sync_branches = vec!["main".to_string(), "staging".to_string()];
    let temp = TempCache::new("sync");

    let mut cache = temp.open();
    let kept = hide_sync_pull_requests(entries.clone(), &sync_branches, &github, &mut cache);
    // PR #3 could not be read, so it stays rather than being guessed away.
    assert_eq!(ids(&kept), ["PR #2", "PR #3", "a1b2c3d"]);

    // A GitHub that knows no pull requests at all: the branch has to come from disk.
    let forgetful = GitHub::new(Box::new(StubGitHub::new()), "acme".into(), "widgets".into());
    let mut cache = temp.open();
    let kept = hide_sync_pull_requests(entries, &sync_branches, &forgetful, &mut cache);
    assert_eq!(ids(&kept), ["PR #2", "PR #3", "a1b2c3d"]);
}

#[test]
fn without_sync_branches_nothing_is_hidden() {
    let stub = StubGitHub::new().pull_request(1, &pr_from(1, "main"));
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let entries = vec![entry("PR #1", Some(1))];
    let temp = TempCache::new("no-sync");

    let mut cache = temp.open();
    let kept = hide_sync_pull_requests(entries, &[], &github, &mut cache);
    assert_eq!(ids(&kept), ["PR #1"]);
    assert!(
        cache.branch_for_pull_request(1).is_none(),
        "nothing was looked up"
    );
}

#[test]
fn a_deployment_record_is_found_under_the_name_the_job_declares() {
    let workflow = INPUT_REF_WORKFLOW.replace("name: production", "name: prod");
    let world = World::new("declared-name", &workflow);
    let deployed = world.sandbox.head();

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(
                110,
                "2026-01-02T00:00:00Z",
                &"f".repeat(40),
            )],
        )
        .jobs(110, &[StubJob::deploy(911, "deploy-api")])
        .log(911, &["nothing useful here"])
        .deployments("prod", &[(17, &deployed)])
        .deployment_statuses(17, 110);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    assert_eq!(context.declared_environment_names(), vec!["prod"]);
    let runs = runs_for(&github, "deploy-production.yml", true);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let target = &set.targets[0];
    assert_eq!(target.sha, deployed);
    assert_eq!(target.sha_source, ShaSource::DeploymentRecord);
}

#[test]
fn no_log_is_read_for_a_job_the_walk_turns_down() {
    let world = World::new("plan-filter", INPUT_REF_WORKFLOW);
    let deployed = world.sandbox.head();

    let stub = std::sync::Arc::new(
        StubGitHub::new()
            .runs(
                "deploy-production.yml",
                &[StubRun::success(111, "2026-01-02T00:00:00Z", &deployed)],
            )
            .jobs(
                111,
                &[
                    StubJob::deploy(912, "compile"),
                    StubJob::deploy(913, "deploy-api"),
                ],
            )
            .log(912, &[&deployed])
            .log(913, &[&deployed]),
    );

    let github = GitHub::new(
        Box::new(support::SharedStub(stub.clone())),
        "acme".into(),
        "widgets".into(),
    );
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", true);
    let set = build_targets(&context, &world.repo, &github, &runs);

    assert!(set.ignored_jobs["compile"].contains("ships"));
    let asked = stub.asked_for();
    assert!(asked.contains(&"log:913".to_string()), "asked: {asked:?}");
    assert!(
        !asked.contains(&"log:912".to_string()),
        "a job turned down later needs no log: {asked:?}"
    );
}

#[test]
fn the_fallback_for_a_pull_request_skips_its_revert() {
    let world = World::new("fallback-revert", PLAIN_WORKFLOW);
    let change = world
        .sandbox
        .commit("services/api/feature.txt", "new", "feat: a thing (#12)");
    let revert = world
        .sandbox
        .empty_commit("Revert \"feat: a thing (#12)\" (#13)");
    world.sandbox.set_default_branch();
    let deployed = world.sandbox.head();

    // No pull request route, so the API answers 404 and the fallback runs.
    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(112, "2026-01-05T00:00:00Z", &deployed)],
        )
        .jobs(112, &[StubJob::deploy(914, "deploy-api")]);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 12);
    assert_eq!(report.commit, change, "the change, not its revert");

    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 13);
    assert_eq!(
        report.commit, revert,
        "the revert is found by its own number"
    );
}

#[test]
fn a_subject_that_only_mentions_revert_does_not_revert() {
    let world = World::new("not-a-revert", PLAIN_WORKFLOW);
    let change = world.sandbox.commit("README.md", "one", "Update README");
    world
        .sandbox
        .empty_commit("Revert the logo and Update README links");
    let after = world.sandbox.head();
    assert!(deplyd_core::history::find_revert(&world.repo, &change, &after).is_empty());

    world.sandbox.empty_commit("Revert \"Update README\"");
    let reverted = world.sandbox.head();
    let found = deplyd_core::history::find_revert(&world.repo, &change, &reverted);
    assert_eq!(found.len(), 1, "the hand-written revert is still found");
}

#[test]
fn a_revert_search_git_could_not_run_is_a_missed_read() {
    let world = World::new("revert-failed", PLAIN_WORKFLOW);
    let change = world.sandbox.commit("README.md", "one", "Update README");
    let unknown = "0".repeat(40);

    assert!(deplyd_core::history::find_revert(&world.repo, &change, &unknown).is_empty());
    assert!(world.repo.missed_a_read(), "git failing is not 'no revert'");

    let head = world.sandbox.head();
    assert!(deplyd_core::history::find_revert(&world.repo, &change, &head).is_empty());
    assert!(!world.repo.missed_a_read());
}

#[test]
fn an_empty_author_is_refused() {
    // git log --author='' matches everyone, reporting the team's work as one
    // person's. Asking for everyone is spelled None.
    let world = World::new("empty-author", PLAIN_WORKFLOW);
    let records = |author| deplyd_core::report::records(&world.repo, &["HEAD"], &[], "API", author);
    assert!(records(Some("   ")).is_err());
    assert!(records(None).is_ok());
}

#[test]
fn a_git_log_that_failed_is_a_missed_read_not_an_empty_history() {
    let world = World::new("log-failed", PLAIN_WORKFLOW);
    let unknown = "0".repeat(40);

    let found = deplyd_core::report::records(&world.repo, &[&unknown], &[], "API", None);
    assert!(found.expect("not an author problem").is_empty());
    assert!(
        world.repo.missed_a_read(),
        "git failing is not 'no commits'"
    );
    assert!(!world.repo.missed_a_read(), "asking clears it");

    let found = deplyd_core::report::records(&world.repo, &["HEAD"], &[], "API", None);
    assert_eq!(found.expect("records").len(), 1);
    assert!(!world.repo.missed_a_read());
}

// ---------------------------------------------------------------------------------
// A change that reached the deploy as a copy
// ---------------------------------------------------------------------------------

/// A world with a change on `feature` and a `release` branch beside it, both from
/// the first commit, on `release`.
fn copy_world(label: &str) -> (World, String) {
    let world = World::new(label, PLAIN_WORKFLOW);
    world.sandbox.branch("release");
    world.sandbox.branch("feature");
    let change = world
        .sandbox
        .commit("services/api/thing.txt", "new", "feat: a thing");
    world.sandbox.switch("release");
    // Else a copy made in the same second has the same parent and the same sha.
    world
        .sandbox
        .commit("README.md", "release", "chore: start the release");
    (world, change)
}

/// The verdict on `change` with production deployed from `deployed`.
fn verdict_at(world: &World, change: &str, deployed: &str) -> verdict::PullRequestReport {
    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(310, "2026-01-05T00:00:00Z", deployed)],
        )
        .jobs(310, &[StubJob::deploy(960, "deploy-api")]);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);
    verdict::commit_report(&context, &world.repo, &set, change)
}

#[test]
fn a_recorded_cherry_pick_is_deployd_as_a_copy() {
    let (world, change) = copy_world("copy-recorded");
    let copy = world.sandbox.cherry_pick(&change, true);

    let report = verdict_at(&world, &change, &copy);
    assert_eq!(report.status, Status::Deplyd);
    assert_eq!(report.targets[0].status, TargetStatus::DeplydAsCopy);
    let found = report.targets[0].copy.as_ref().expect("the copy is named");
    assert_eq!(found.how, "recorded cherry-pick");
    assert_eq!(found.commit, world.sandbox.short(&copy));
}

#[test]
fn a_cherry_pick_without_its_trailer_is_found_by_its_patch() {
    let (world, change) = copy_world("copy-unrecorded");
    let copy = world.sandbox.cherry_pick(&change, false);

    let report = verdict_at(&world, &change, &copy);
    assert_eq!(report.targets[0].status, TargetStatus::DeplydAsCopy);
    let found = report.targets[0].copy.as_ref().expect("the copy is named");
    assert_eq!(found.how, "identical change");
    assert_eq!(found.commit, world.sandbox.short(&copy));
}

#[test]
fn a_copy_under_another_subject_is_found_but_not_named() {
    let (world, change) = copy_world("copy-renamed");
    let copy = world.sandbox.commit(
        "services/api/thing.txt",
        "new",
        "chore: bring the thing over",
    );

    let report = verdict_at(&world, &change, &copy);
    assert_eq!(report.targets[0].status, TargetStatus::DeplydAsCopy);
    let found = report.targets[0].copy.as_ref().expect("a copy");
    assert!(found.commit.is_empty(), "no commit carries its subject");
}

#[test]
fn a_copy_that_was_reverted_is_reverted() {
    let (world, change) = copy_world("copy-reverted");
    let copy = world.sandbox.cherry_pick(&change, true);
    let revert = world.sandbox.revert(&copy);

    let report = verdict_at(&world, &change, &revert);
    assert_eq!(report.status, Status::Reverted);
    let entry = &report.targets[0];
    assert_eq!(entry.status, TargetStatus::Reverted);
    let found = entry.copy.as_ref().expect("the copy is named");
    assert_eq!(found.commit, world.sandbox.short(&copy));
    assert_eq!(entry.reverts.len(), 1);
    assert_eq!(entry.reverts[0].commit, world.sandbox.short(&revert));
}

#[test]
fn an_unrecorded_copy_that_was_reverted_is_not_named_by_its_revert() {
    let (world, change) = copy_world("copy-unrecorded-reverted");
    let copy = world.sandbox.cherry_pick(&change, false);
    let revert = world.sandbox.revert(&copy);

    let report = verdict_at(&world, &change, &revert);
    let entry = &report.targets[0];
    assert_eq!(entry.status, TargetStatus::Reverted);
    let found = entry.copy.as_ref().expect("the copy is named");
    assert_eq!(found.commit, world.sandbox.short(&copy), "not the revert");
    assert_eq!(entry.reverts.len(), 1);
    assert_eq!(entry.reverts[0].commit, world.sandbox.short(&revert));
}

#[test]
fn a_change_picked_again_after_its_copy_was_reverted_is_live() {
    let (world, change) = copy_world("copy-picked-twice");
    let first = world.sandbox.cherry_pick(&change, true);
    world.sandbox.revert(&first);
    let second = world.sandbox.cherry_pick(&change, true);

    let report = verdict_at(&world, &change, &second);
    assert_eq!(report.targets[0].status, TargetStatus::DeplydAsCopy);
    let found = report.targets[0].copy.as_ref().expect("the copy is named");
    assert_eq!(
        found.commit,
        world.sandbox.short(&second),
        "the newest copy"
    );
}

#[test]
fn a_copy_changed_while_resolving_a_conflict_is_not_deployd() {
    let (world, change) = copy_world("copy-resolved");
    // The same file and subject, other contents: what a resolved conflict leaves.
    let copy = world
        .sandbox
        .commit("services/api/thing.txt", "resolved", "feat: a thing");

    let report = verdict_at(&world, &change, &copy);
    assert_eq!(report.status, Status::NotDeplyd);
    assert!(report.targets[0].copy.is_none());
}

#[test]
fn a_reverted_copy_under_another_subject_stays_deployd_without_doubt() {
    let (world, change) = copy_world("copy-renamed-reverted");
    let copy = world.sandbox.commit(
        "services/api/thing.txt",
        "new",
        "chore: bring the thing over",
    );
    let revert = world.sandbox.revert(&copy);

    // git cherry still sees the patch, and there is no commit to find reverts of.
    let report = verdict_at(&world, &change, &revert);
    let entry = &report.targets[0];
    assert_eq!(entry.status, TargetStatus::DeplydAsCopy);
    assert!(!entry.uncertain, "rare enough for a warning, not a doubt");
    assert!(entry.reverts.is_empty());
    let found = entry.copy.as_ref().expect("a copy");
    assert!(found.commit.is_empty());
}

#[test]
fn a_revert_behind_five_hundred_newer_reverts_still_marks_the_change() {
    let world = World::new("reverted-long-ago", PLAIN_WORKFLOW);
    let change = world
        .sandbox
        .commit("services/api/thing.txt", "new", "feat: a thing (#603)");
    world.sandbox.revert(&change);
    // Made-up shas will do: the listing reads what a revert names, not what it undid.
    let newer: Vec<String> = (1..=500u32)
        .map(|step| format!("Revert \"chore: step {step}\"\n\nThis reverts commit {step:040x}."))
        .collect();
    world.sandbox.empty_commits(&newer);
    let deployed = world.sandbox.head();

    let reverted = deplyd_core::history::reverted_commits(&world.repo, &deployed);
    assert!(
        deplyd_core::history::was_reverted(&world.sandbox.short(&change), &reverted),
        "an old revert still holds"
    );
}

#[test]
fn a_reverted_copy_is_found_past_newer_commits_quoting_its_subject() {
    let (world, change) = copy_world("copy-reverted-quoted");
    let copy = world.sandbox.cherry_pick(&change, false);
    let revert = world.sandbox.revert(&copy);
    for part in 1..=5 {
        world
            .sandbox
            .empty_commit(&format!("feat: a thing, part {part}"));
    }
    let deployed = world.sandbox.head();

    let report = verdict_at(&world, &change, &deployed);
    let entry = &report.targets[0];
    assert_eq!(entry.status, TargetStatus::Reverted);
    let found = entry.copy.as_ref().expect("the copy is named");
    assert_eq!(found.commit, world.sandbox.short(&copy));
    assert_eq!(entry.reverts[0].commit, world.sandbox.short(&revert));
}

#[test]
fn a_revert_of_only_some_files_leaves_the_change_deployd_with_doubt() {
    let world = World::new("reverted-partly", PLAIN_WORKFLOW);
    world
        .sandbox
        .commit("services/api/a.txt", "old", "chore: a");
    world
        .sandbox
        .commit("services/api/b.txt", "old", "chore: b");
    std::fs::write(world.sandbox.path().join("services/api/a.txt"), "new").expect("write");
    let change = world
        .sandbox
        .commit("services/api/b.txt", "new", "feat: two files");
    // Undoes a.txt only, under the message git writes for a whole revert.
    let message = format!("Revert \"feat: two files\"\n\nThis reverts commit {change}.");
    let revert = world.sandbox.commit("services/api/a.txt", "old", &message);

    let report = verdict_at(&world, &change, &revert);
    let entry = &report.targets[0];
    assert_eq!(entry.status, TargetStatus::Deplyd, "b.txt is still live");
    assert!(entry.uncertain, "a.txt is not");
    assert_eq!(entry.reverts.len(), 1, "the partial revert is named");
    assert_eq!(entry.reverts[0].commit, world.sandbox.short(&revert));
    assert_eq!(report.status, Status::Deplyd);
    assert_eq!(verdict::exit_code(report.status, report.uncertain), 7);

    // Putting a.txt back puts the whole change back.
    let restored = world.sandbox.revert(&revert);
    let report = verdict_at(&world, &change, &restored);
    let entry = &report.targets[0];
    assert_eq!(entry.status, TargetStatus::Deplyd);
    assert!(!entry.uncertain);
    assert!(entry.reverts.is_empty());
}

#[test]
fn a_branch_merged_again_after_its_merge_was_reverted() {
    let world = World::new("merged-again", PLAIN_WORKFLOW);
    world.sandbox.branch("feature");
    world
        .sandbox
        .commit("services/api/thing.txt", "new", "feat: a thing");
    world.sandbox.switch("main");
    let first = world.sandbox.merge_pull_request(
        1,
        "feature",
        "feat: a thing",
        "2026-01-02T00:00:00+00:00",
    );
    world.sandbox.revert_merge(&first);
    world.sandbox.switch("feature");
    world
        .sandbox
        .commit("services/api/other.txt", "new", "fix: the thing");
    world.sandbox.switch("main");
    let second = world.sandbox.merge_pull_request(
        2,
        "feature",
        "fix: the thing",
        "2026-01-03T00:00:00+00:00",
    );

    // git does not bring back what the first merge brought: it counts as merged.
    assert!(!world.sandbox.path().join("services/api/thing.txt").exists());
    assert_eq!(verdict_at(&world, &first, &second).status, Status::Reverted);
    assert_eq!(verdict_at(&world, &second, &second).status, Status::Deplyd);
}

#[test]
fn a_change_reverted_on_one_side_of_a_criss_cross_merge_stays_reverted() {
    let world = World::new("criss-cross", PLAIN_WORKFLOW);
    world.sandbox.branch("left");
    let left = world
        .sandbox
        .commit("services/api/left.txt", "left", "feat: left");
    world.sandbox.branch("left-start");
    world.sandbox.switch("main");
    world.sandbox.branch("right");
    let right = world
        .sandbox
        .commit("services/api/right.txt", "right", "feat: right");

    // Each side merges the other's first commit, so main has two merge bases.
    world.sandbox.switch("left");
    world
        .sandbox
        .merge_branch("right", "2026-01-02T00:00:00+00:00");
    world.sandbox.revert(&right);
    world.sandbox.switch("right");
    world
        .sandbox
        .merge_branch("left-start", "2026-01-02T00:00:00+00:00");
    world.sandbox.switch("main");
    world
        .sandbox
        .merge_branch("left", "2026-01-03T00:00:00+00:00");
    world
        .sandbox
        .merge_branch("right", "2026-01-04T00:00:00+00:00");
    let deployed = world.sandbox.head();

    assert!(!world.sandbox.path().join("services/api/right.txt").exists());
    let report = verdict_at(&world, &right, &deployed);
    assert_eq!(report.status, Status::Reverted);
    assert!(!report.uncertain);
    let report = verdict_at(&world, &left, &deployed);
    assert_eq!(report.status, Status::Deplyd);
    assert!(!report.uncertain);
}

#[test]
fn a_commit_whose_merge_was_reverted_is_reverted_after_the_branch_merges_again() {
    let world = World::new("merged-again-commit", PLAIN_WORKFLOW);
    world.sandbox.branch("feature");
    let change = world
        .sandbox
        .commit("services/api/thing.txt", "new", "feat: a thing");
    world.sandbox.switch("main");
    let first = world.sandbox.merge_pull_request(
        1,
        "feature",
        "feat: a thing",
        "2026-01-02T00:00:00+00:00",
    );
    let revert = world.sandbox.revert_merge(&first);
    world.sandbox.switch("feature");
    let fix = world
        .sandbox
        .commit("services/api/other.txt", "new", "fix: the thing");
    world.sandbox.switch("main");
    let second = world.sandbox.merge_pull_request(
        2,
        "feature",
        "fix: the thing",
        "2026-01-03T00:00:00+00:00",
    );

    assert!(!world.sandbox.path().join("services/api/thing.txt").exists());
    let report = verdict_at(&world, &change, &second);
    assert_eq!(report.status, Status::Reverted);
    assert_eq!(
        report.targets[0].reverts[0].commit,
        world.sandbox.short(&revert)
    );

    let reverted = deplyd_core::history::reverted_commits(&world.repo, &second);
    assert!(deplyd_core::history::was_reverted(
        &world.sandbox.short(&change),
        &reverted
    ));
    assert!(
        !deplyd_core::history::was_reverted(&world.sandbox.short(&fix), &reverted),
        "the second merge brought it in"
    );
}

/// Two jobs, each deploying its own directory.
const TWO_SCOPE_WORKFLOW: &str = "\
name: Deploy production
on:
  push:
    branches: [main]
jobs:
  deploy-api:
    runs-on: ubuntu-latest
    environment:
      name: production
    defaults:
      run:
        working-directory: services/api
    steps:
      - uses: actions/checkout@v4
      - name: Ship
        run: echo ship
  deploy-web:
    runs-on: ubuntu-latest
    environment:
      name: production
    defaults:
      run:
        working-directory: services/web
    steps:
      - uses: actions/checkout@v4
      - name: Ship
        run: echo ship
";

/// A world with API and WEB, and a change touching a file in each.
fn two_scope_change(label: &str) -> (World, String) {
    let world = World::new(label, TWO_SCOPE_WORKFLOW);
    world
        .sandbox
        .commit("services/web/page.txt", "old", "chore: a page");
    std::fs::write(world.sandbox.path().join("services/api/start.txt"), "new").expect("write");
    let change = world
        .sandbox
        .commit("services/web/page.txt", "new", "feat: both sides");
    (world, change)
}

/// The verdict on `change` with API and WEB both deployed from `deployed`.
fn verdict_on_both(world: &World, change: &str, deployed: &str) -> verdict::PullRequestReport {
    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(320, "2026-01-05T00:00:00Z", deployed)],
        )
        .jobs(
            320,
            &[
                StubJob::deploy(970, "deploy-api"),
                StubJob::deploy(971, "deploy-web"),
            ],
        );

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);
    verdict::commit_report(&context, &world.repo, &set, change)
}

fn target_named<'a>(
    report: &'a verdict::PullRequestReport,
    label: &str,
) -> &'a verdict::PullRequestTargetReport {
    report
        .targets
        .iter()
        .find(|entry| entry.label == label)
        .expect("the target is judged")
}

#[test]
fn a_revert_of_the_api_files_reverts_only_the_api_target() {
    let (world, change) = two_scope_change("reverted-api-only");
    // Undoes the API file only, under the message git writes for a whole revert.
    let message = format!("Revert \"feat: both sides\"\n\nThis reverts commit {change}.");
    let revert = world
        .sandbox
        .commit("services/api/start.txt", "one", &message);

    let report = verdict_on_both(&world, &change, &revert);
    let api = target_named(&report, "API");
    assert_eq!(api.status, TargetStatus::Reverted);
    assert_eq!(api.reverts[0].commit, world.sandbox.short(&revert));
    let web = target_named(&report, "WEB");
    assert_eq!(web.status, TargetStatus::Deplyd);
    assert!(!web.uncertain);
    assert!(web.reverts.is_empty(), "it undid nothing in WEB");
    assert_eq!(report.status, Status::Reverted);
}

#[test]
fn a_full_revert_reverts_every_target() {
    let (world, change) = two_scope_change("reverted-both");
    let revert = world.sandbox.revert(&change);

    let report = verdict_on_both(&world, &change, &revert);
    assert_eq!(target_named(&report, "API").status, TargetStatus::Reverted);
    assert_eq!(target_named(&report, "WEB").status, TargetStatus::Reverted);
    assert_eq!(report.status, Status::Reverted);
}
