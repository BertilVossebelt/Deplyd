//! Which jobs are targets, and what makes a target uncertain.

use deplyd_core::github::GitHub;
use deplyd_core::targets::{self};

use crate::support::{PLAIN_WORKFLOW, StubGitHub, StubJob, StubRun};

use super::*;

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

#[test]
fn an_empty_ignore_jobs_ignores_nothing() {
    let world = World::new("ignore-nothing", PLAIN_WORKFLOW);
    let defaults = world.context("production").ignore_jobs;
    assert!(!defaults.is_empty(), "without the key the defaults apply");

    std::fs::write(
        world.sandbox.path().join(".deplyd.json"),
        r#"{ "ignoreJobs": [] }"#,
    )
    .expect("write");

    let ignore_jobs = world.context("production").ignore_jobs;
    assert!(ignore_jobs.is_empty(), "got: {ignore_jobs:?}");
}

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
