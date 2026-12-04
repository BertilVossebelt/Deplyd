//! What is remembered between runs.

use deplyd_core::github::GitHub;
use deplyd_core::targets::{self, ShaSource};

use crate::support::{INPUT_REF_WORKFLOW, StubGitHub, StubJob, StubRun, TempCache};

use super::*;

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
