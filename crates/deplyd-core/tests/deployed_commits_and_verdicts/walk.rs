//! The walk over the runs: which runs it reads, and when it stops.

use deplyd_core::command_context::Context;
use deplyd_core::github::{DEFAULT_LOOK_BACK, GitHub};
use deplyd_core::targets::{self};
use deplyd_core::verdict::{self, Status};

use crate::support::{INPUT_REF_WORKFLOW, PLAIN_WORKFLOW, StubGitHub, StubJob, StubRun};

use super::*;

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

const WORKER_WORKFLOW: &str = "name: Deploy worker
on:
  workflow_dispatch:
jobs:
  deploy-worker:
    runs-on: ubuntu-latest
    environment:
      name: production
    steps:
      - uses: actions/checkout@v4
      - name: Build
        run: echo build
      - name: Ship
        run: echo ship
";

#[test]
fn a_workflow_that_deploys_rarely_is_still_read() {
    let world = World::new("rare-workflow", MIXED_WORKFLOW);
    world.sandbox.workflow("deploy-worker.yml", WORKER_WORKFLOW);
    let old = world.sandbox.head();
    let new = world
        .sandbox
        .commit("services/api/start.txt", "two", "feat: change");

    let api_runs: Vec<StubRun> = [
        "2026-01-09T00:00:00Z",
        "2026-01-08T00:00:00Z",
        "2026-01-07T00:00:00Z",
        "2026-01-06T00:00:00Z",
    ]
    .iter()
    .enumerate()
    .map(|(index, created)| StubRun::success(10 + index as u64, created, &new))
    .collect();
    let mut stub = StubGitHub::new()
        .runs("deploy-production.yml", &api_runs)
        .runs(
            "deploy-worker.yml",
            &[StubRun::success(20, "2026-01-01T00:00:00Z", &old)],
        )
        .jobs(20, &[StubJob::deploy(200, "deploy-worker")]);
    for id in 10..14u64 {
        stub = stub.jobs(id, &[StubJob::deploy(100 + id, "deploy-api")]);
    }
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");

    let mut runs = runs_for(&github, "deploy-production.yml", false);
    let mut worker_runs = github
        .runs_for_workflow("deploy-worker.yml", DEFAULT_LOOK_BACK)
        .expect("runs");
    for run in &mut worker_runs {
        run.workflow_file = "deploy-worker.yml".into();
        run.workflow_token = "deployworker".into();
    }
    runs.extend(worker_runs);
    runs.sort_by(|a, b| b.started_at().cmp(a.started_at()));
    let set = build_targets(&context, &world.repo, &github, &runs);

    let worker = set.get("WORKER").expect("the worker target");
    assert_eq!(worker.sha, old, "the worker last deployed the old commit");

    let report = verdict::commit_report(&context, &world.repo, &set, &new);
    assert_eq!(
        report.status,
        Status::NotDeplyd,
        "the worker does not have it"
    );
}

/// A workflow whose newest run deployed `new` but cannot be read, and whose run before
/// it deployed `old`.
fn newest_run_unreadable(label: &str) -> (World, Context, targets::TargetSet, String, String) {
    let world = World::new(label, INPUT_REF_WORKFLOW);
    let old = world.sandbox.head();
    let new = world
        .sandbox
        .commit("services/api/start.txt", "two", "feat: change");

    // No log and no deployment record for the newest run.
    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[
                StubRun::success(31, "2026-01-09T00:00:00Z", &new),
                StubRun::success(30, "2026-01-01T00:00:00Z", &old),
            ],
        )
        .jobs(31, &[StubJob::deploy(310, "deploy-api")])
        .jobs(30, &[StubJob::deploy(300, "deploy-api")])
        .log(300, &[&old]);
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", true);
    let set = build_targets(&context, &world.repo, &github, &runs);
    (world, context, set, old, new)
}

#[test]
fn an_unreadable_newest_run_leaves_the_target_to_the_run_before() {
    let (world, context, set, old, new) = newest_run_unreadable("newest-unreadable");
    let target = &set.targets[0];
    assert_eq!(target.run_id, 30);
    assert_eq!(target.sha, old);
    assert!(target.uncertain(), "a newer deploy may have changed it");

    // Not in the older deploy says nothing about the newer one.
    let report = verdict::commit_report(&context, &world.repo, &set, &new);
    assert_eq!(report.status, Status::Unlikely);
    assert_eq!(
        report.targets[0].reasons[0],
        "run 31 could not be read, so this is run 30"
    );

    // In the older deploy, so most likely in the newer one too.
    let report = verdict::commit_report(&context, &world.repo, &set, &old);
    assert_eq!(report.status, Status::Likely);
}

#[test]
fn a_target_that_was_left_out_can_still_hold_the_change() {
    let (world, github, context, mut set, _) = deployed_world("left-out");
    set.missing.push("WORKER".into());

    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 412);
    let worker = report
        .targets
        .iter()
        .find(|entry| entry.label == "WORKER")
        .expect("the left-out target");
    assert_eq!(worker.status, Status::Unlikely);
    assert_eq!(report.status, Status::Unlikely, "API alone is not enough");
}

#[test]
fn a_target_with_no_readable_run_is_unknown_not_left_out() {
    let world = World::new("no-readable-run", INPUT_REF_WORKFLOW);
    let old = world.sandbox.head();
    let new = world
        .sandbox
        .commit("services/api/start.txt", "two", "feat: change");

    // No log and no deployment record for any run.
    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[
                StubRun::success(31, "2026-01-09T00:00:00Z", &new),
                StubRun::success(30, "2026-01-01T00:00:00Z", &old),
            ],
        )
        .jobs(31, &[StubJob::deploy(310, "deploy-api")])
        .jobs(30, &[StubJob::deploy(300, "deploy-api")]);
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", true);
    let set = build_targets(&context, &world.repo, &github, &runs);

    assert!(set.targets.is_empty());
    assert!(set.missing.is_empty(), "it was deployed, only not readable");

    let report = verdict::commit_report(&context, &world.repo, &set, &new);
    assert_eq!(report.status, Status::Unknown);
    assert_eq!(
        report.targets[0].reasons[0],
        "run 31 has no readable log, and no deployment record names a commit this clone has"
    );
}

#[test]
fn of_two_overlapping_deploys_the_one_that_finished_last_counts() {
    let world = World::new("overlapping-deploys", PLAIN_WORKFLOW);
    let old = world.sandbox.head();
    let new = world
        .sandbox
        .commit("services/api/start.txt", "two", "feat: change");

    // The slow deploy of the old commit started first and finished last.
    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[
                StubRun::success(41, "2026-01-02T10:01:00Z", &new).finished("2026-01-02T10:05:00Z"),
                StubRun::success(40, "2026-01-02T10:00:00Z", &old).finished("2026-01-02T10:08:00Z"),
            ],
        )
        .jobs(41, &[StubJob::deploy(410, "deploy-api")])
        .jobs(40, &[StubJob::deploy(400, "deploy-api")]);
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);

    assert_eq!(set.targets[0].run_id, 40);
    assert_eq!(set.targets[0].sha, old);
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
