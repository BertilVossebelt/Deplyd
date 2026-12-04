//! A change that reached the deploy as a copy.

use deplyd_core::verdict::Status;

use super::*;

#[test]
fn a_recorded_cherry_pick_is_deployd() {
    let (world, change) = copy_world("copy-recorded");
    let copy = world.sandbox.cherry_pick(&change, true);

    let report = verdict_at(&world, &change, &copy);
    assert_eq!(report.status, Status::Deplyd);
    assert_eq!(report.targets[0].status, Status::Deplyd);
}

#[test]
fn a_cherry_pick_without_its_trailer_is_found_by_its_patch() {
    let (world, change) = copy_world("copy-unrecorded");
    let copy = world.sandbox.cherry_pick(&change, false);

    let report = verdict_at(&world, &change, &copy);
    assert_eq!(
        report.targets[0].status,
        Status::Deplyd,
        "the copy has a commit to check for reverts"
    );
}

#[test]
fn a_copy_under_another_subject_is_likely() {
    let (world, change) = copy_world("copy-renamed");
    let copy = world.sandbox.commit(
        "services/api/thing.txt",
        "new",
        "chore: bring the thing over",
    );

    let report = verdict_at(&world, &change, &copy);
    let entry = &report.targets[0];
    assert_eq!(
        entry.status,
        Status::Likely,
        "no commit carries its subject, so its reverts cannot be checked"
    );
}

#[test]
fn a_copy_that_was_reverted_is_reverted() {
    let (world, change) = copy_world("copy-reverted");
    let copy = world.sandbox.cherry_pick(&change, true);
    let revert = world.sandbox.revert(&copy);

    let report = verdict_at(&world, &change, &revert);
    assert_eq!(report.status, Status::NotDeplyd);
    let entry = &report.targets[0];
    assert_eq!(entry.status, Status::NotDeplyd);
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
    assert_eq!(entry.status, Status::NotDeplyd);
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
    assert_eq!(report.targets[0].status, Status::Deplyd);
    assert!(report.targets[0].reverts.is_empty(), "the newest copy");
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
}

#[test]
fn a_reverted_copy_under_another_subject_stays_deployd_with_doubt() {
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
    assert_eq!(
        entry.status,
        Status::Likely,
        "the revert cannot be looked for"
    );
    assert!(entry.reverts.is_empty());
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
    assert_eq!(entry.status, Status::NotDeplyd);
    assert_eq!(entry.reverts[0].commit, world.sandbox.short(&revert));
}
