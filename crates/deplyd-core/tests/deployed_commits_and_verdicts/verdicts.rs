//! Verdicts on a pull request.

use deplyd_core::github::GitHub;
use deplyd_core::verdict::{self, Status};

use crate::support::{PLAIN_WORKFLOW, StubGitHub, StubJob, StubRun};

use super::*;

#[test]
fn a_merged_change_inside_the_deployed_commit_is_live() {
    let (world, github, context, set, _) = deployed_world("live");
    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 412);

    assert_eq!(report.status, Status::Deplyd);
    assert_eq!(report.targets.len(), 1);
    assert_eq!(report.targets[0].status, Status::Deplyd);
    assert_eq!(verdict::exit_code(report.status), 1);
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
    assert_eq!(verdict::exit_code(report.status), 3);
}

#[test]
fn a_deployed_commit_git_cannot_read_makes_the_verdict_unknown() {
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
    assert_eq!(
        report.status,
        Status::Unknown,
        "git failing is not 'not deployed'"
    );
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
    assert_eq!(report.status, Status::NotDeplyd);
    assert_eq!(report.state, "OPEN");
    assert_eq!(report.reasons, vec!["not merged, still open".to_string()]);
    assert_eq!(verdict::exit_code(report.status), 3);
}

#[test]
fn a_pull_request_nobody_can_see_is_not_found() {
    let (world, github, context, set, _) = deployed_world("missing");
    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 9999);

    assert_eq!(report.status, Status::Unknown);
    assert!(report.commit.is_empty());
    assert_eq!(verdict::exit_code(report.status), 10);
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
    assert_eq!(verdict::exit_code(report.status), 3);
}

#[test]
fn a_failed_newer_run_on_an_unknown_commit_makes_a_live_change_uncertain() {
    let (world, github, context, mut set, _) = deployed_world("uncertain");
    set.targets[0].concerns.push(deplyd_core::targets::Concern {
        run_id: 999,
        state: "failed".into(),
        commit: None,
    });

    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 412);
    assert_eq!(report.status, Status::Uncertain);
    assert_eq!(report.targets[0].reasons[0], "run 999 failed");
    assert_eq!(
        verdict::exit_code(report.status),
        8,
        "a gate must never be told shipped on evidence deplyd has questioned"
    );
}

#[test]
fn a_failed_newer_run_that_agrees_about_the_change_casts_no_doubt() {
    let (world, github, context, mut set, _) = deployed_world("newer-agrees");
    let deployed = set.targets[0].sha.clone();
    set.targets[0].concerns.push(deplyd_core::targets::Concern {
        run_id: 999,
        state: "failed".into(),
        commit: Some(deployed),
    });

    let report = verdict::pull_request_report(&context, &world.repo, &github, &set, 412);
    assert_eq!(report.status, Status::Deplyd);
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
