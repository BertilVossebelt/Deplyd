//! Finding the commit each target deployed, and when.

use deplyd_core::github::GitHub;
use deplyd_core::targets::{self, ShaSource};

use crate::support::{INPUT_REF_WORKFLOW, PLAIN_WORKFLOW, StubGitHub, StubJob, StubRun, TempCache};

use super::*;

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
