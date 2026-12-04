//! A merge commit missing from the deploy while its branch got in.

use deplyd_core::verdict::Status;

use crate::support::PLAIN_WORKFLOW;

use super::*;

/// A branch merged into staging and then into main by a second pull request, with
/// staging thrown away: the staging merge is gone, the branch is not.
fn branch_merged_twice(label: &str) -> (World, String) {
    let world = World::new(label, PLAIN_WORKFLOW);
    world.sandbox.branch("feature");
    world
        .sandbox
        .commit("services/api/thing.txt", "new", "feat: a thing");
    world.sandbox.switch("main");
    world.sandbox.branch("staging");
    world
        .sandbox
        .commit("README.md", "staging", "chore: only on staging");
    let staging_merge =
        world
            .sandbox
            .merge_pull_request(701, "feature", "feat: a thing", "2026-01-02T00:00:00Z");
    world.sandbox.switch("main");
    world
        .sandbox
        .merge_pull_request(702, "feature", "feat: a thing", "2026-01-03T00:00:00Z");
    (world, staging_merge)
}

#[test]
fn a_merge_left_out_of_the_deploy_is_deployd_when_its_branch_got_in() {
    let (world, staging_merge) = branch_merged_twice("branch-merged-twice");
    let deployed = world.sandbox.head();

    let report = verdict_at(&world, &staging_merge, &deployed);
    assert_eq!(report.status, Status::Deplyd);
    assert_eq!(report.targets[0].status, Status::Deplyd);
}

#[test]
fn a_merge_whose_branch_got_in_and_was_reverted_is_reverted() {
    let (world, staging_merge) = branch_merged_twice("branch-merged-twice-reverted");
    let main_merge = world.sandbox.head();
    let revert = world.sandbox.revert_merge(&main_merge);

    let report = verdict_at(&world, &staging_merge, &revert);
    assert_eq!(report.status, Status::NotDeplyd);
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
    assert_eq!(
        verdict_at(&world, &first, &second).status,
        Status::NotDeplyd
    );
    assert_eq!(verdict_at(&world, &second, &second).status, Status::Deplyd);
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
    assert_eq!(report.status, Status::NotDeplyd);
    assert_eq!(
        report.targets[0].reverts[0].commit,
        world.sandbox.short(&revert)
    );

    let reverted = deplyd_core::git::reverted_commits(&world.repo, &second);
    assert!(deplyd_core::git::was_reverted(
        &world.sandbox.short(&change),
        &reverted
    ));
    assert!(
        !deplyd_core::git::was_reverted(&world.sandbox.short(&fix), &reverted),
        "the second merge brought it in"
    );
}
