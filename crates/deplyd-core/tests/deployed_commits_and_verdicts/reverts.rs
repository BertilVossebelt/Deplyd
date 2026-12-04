//! Reverts: of the change, of a revert, of a merge, and of some files only.

use deplyd_core::github::GitHub;
use deplyd_core::verdict::{self, Status};

use crate::support::{PLAIN_WORKFLOW, StubGitHub, StubJob, StubRun};

use super::*;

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
        Status::NotDeplyd,
        "ancestry alone would have called this live"
    );
    assert!(
        !report.targets[0].reverts.is_empty(),
        "and it names the revert"
    );
    assert!(report.targets[0].reasons[0].starts_with("reverted by "));
    assert_eq!(verdict::exit_code(report.status), 3);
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

    let reverted = deplyd_core::git::reverted_commits(&world.repo, &deployed);
    assert_eq!(reverted, vec![revert], "only the revert is still undone");
}

#[test]
fn a_subject_that_only_mentions_revert_does_not_revert() {
    let world = World::new("not-a-revert", PLAIN_WORKFLOW);
    let change = world.sandbox.commit("README.md", "one", "Update README");
    world
        .sandbox
        .empty_commit("Revert the logo and Update README links");
    let after = world.sandbox.head();
    assert!(deplyd_core::git::find_revert(&world.repo, &change, &after).is_empty());

    world.sandbox.empty_commit("Revert \"Update README\"");
    let reverted = world.sandbox.head();
    let found = deplyd_core::git::find_revert(&world.repo, &change, &reverted);
    assert_eq!(found.len(), 1, "the hand-written revert is still found");
}

#[test]
fn a_revert_of_another_commit_with_the_same_subject_does_not_revert() {
    let world = World::new("same-subject-revert", PLAIN_WORKFLOW);
    let change = world.sandbox.commit("README.md", "one", "Update README");
    let later = world.sandbox.commit("README.md", "two", "Update README");
    world.sandbox.revert(&later);
    let deployed = world.sandbox.head();

    let found = deplyd_core::git::find_revert(&world.repo, &change, &deployed);
    assert!(found.is_empty(), "the revert names the later commit");
}

#[test]
fn a_change_picked_again_after_its_revert_is_live() {
    let (world, change) = copy_world("relanded");
    world
        .sandbox
        .merge_branch("feature", "2026-01-02T00:00:00Z");
    world.sandbox.revert(&change);
    let relanded = world.sandbox.cherry_pick(&change, true);

    let report = verdict_at(&world, &change, &relanded);
    assert_eq!(report.status, Status::Deplyd);
}

#[test]
fn a_copy_made_before_the_revert_stays_reverted() {
    let (world, change) = copy_world("copied-then-reverted");
    world.sandbox.cherry_pick(&change, true);
    world
        .sandbox
        .merge_branch("feature", "2026-01-02T00:00:00Z");
    let revert = world.sandbox.revert(&change);

    let report = verdict_at(&world, &change, &revert);
    assert_eq!(report.status, Status::NotDeplyd);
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

    let reverted = deplyd_core::git::reverted_commits(&world.repo, &deployed);
    assert!(
        deplyd_core::git::was_reverted(&world.sandbox.short(&change), &reverted),
        "an old revert still holds"
    );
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
    assert_eq!(
        entry.status,
        Status::Uncertain,
        "b.txt is still live, a.txt is not"
    );
    assert_eq!(entry.reverts.len(), 1, "the partial revert is named");
    assert_eq!(entry.reverts[0].commit, world.sandbox.short(&revert));
    assert_eq!(report.status, Status::Uncertain);
    assert_eq!(verdict::exit_code(report.status), 8);

    // Putting a.txt back puts the whole change back.
    let restored = world.sandbox.revert(&revert);
    let report = verdict_at(&world, &change, &restored);
    let entry = &report.targets[0];
    assert_eq!(entry.status, Status::Deplyd);
    assert!(entry.reverts.is_empty());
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
    assert_eq!(report.status, Status::NotDeplyd);
    let report = verdict_at(&world, &left, &deployed);
    assert_eq!(report.status, Status::Deplyd);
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
    assert_eq!(api.status, Status::NotDeplyd);
    assert_eq!(api.reverts[0].commit, world.sandbox.short(&revert));
    let web = target_named(&report, "WEB");
    assert_eq!(web.status, Status::Deplyd);
    assert!(web.reverts.is_empty(), "it undid nothing in WEB");
    assert_eq!(report.status, Status::NotDeplyd);
}

#[test]
fn a_full_revert_reverts_every_target() {
    let (world, change) = two_scope_change("reverted-both");
    let revert = world.sandbox.revert(&change);

    let report = verdict_on_both(&world, &change, &revert);
    assert_eq!(target_named(&report, "API").status, Status::NotDeplyd);
    assert_eq!(target_named(&report, "WEB").status, Status::NotDeplyd);
    assert_eq!(report.status, Status::NotDeplyd);
}
