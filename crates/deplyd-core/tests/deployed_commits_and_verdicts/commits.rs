//! Asking about a commit rather than a pull request.

use deplyd_core::github::GitHub;
use deplyd_core::verdict::{self, Status};

use crate::support::{PLAIN_WORKFLOW, StubGitHub, StubJob, StubRun};

use super::*;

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
    assert_eq!(verdict::exit_code(report.status), 1);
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
    assert_eq!(verdict::exit_code(report.status), 3);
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

    assert_eq!(report.status, Status::Unknown);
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
