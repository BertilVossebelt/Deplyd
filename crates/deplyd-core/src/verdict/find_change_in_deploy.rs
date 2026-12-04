//! Finding a change in a deployed commit: as an ancestor, through its merged
//! branch or as a copy, and not undone by a revert.

use crate::git::Repo;
use crate::git::{self, CommitLine};
use crate::targets::Target;

use super::*;

/// Finds out if the change is in a deployed commit: as an ancestor, through its
/// merged branch or as a copy, and not undone by a revert.
pub(super) fn find_change(
    repo: &Repo,
    target: &Target,
    commit: &str,
    deployed: &str,
    files: &[String],
) -> Finding {
    let mut finding = Finding::default();

    // A merge commit can be gone while the branch it merged reached the target
    // through another merge, such as after a force push to the target branch.
    let mut commit = commit.to_string();
    if !repo.is_ancestor(&commit, deployed) {
        let branch_head = repo.resolve_commit(&format!("{commit}^2"));
        match branch_head {
            Some(head) if repo.is_ancestor(&head, deployed) => {
                let message = format!(
                    "its merged branch, {}, is in {}",
                    short(&head),
                    short(deployed)
                );
                finding.reasons.push(message);
                commit = head;
            }
            _ => return find_copy_of(repo, target, &commit, deployed, files),
        }
    }

    // A revert is an ancestor too, so say which of the two happened.
    let reverts = git::find_revert(repo, &commit, deployed);
    match undone_in_target(repo, target, files, reverts) {
        Undone::All(reverts) => {
            // A copy cherry-picked after every revert brought the change back.
            if let Some(copy) = git::find_copy(repo, &commit, deployed)
                && !copy.sha.is_empty()
                && reverts
                    .iter()
                    .all(|revert| repo.is_ancestor(&revert.sha, &copy.sha))
            {
                return find_copy_of(repo, target, &commit, deployed, files);
            }
            finding
                .reasons
                .push(format!("reverted by {}", joined_shas(&reverts)));
            finding.reverts = reverts;
            return finding;
        }
        Undone::Part(reverts) => {
            let message = format!("partly reverted by {}", joined_shas(&reverts));
            finding.conflicts.push(message);
            finding.reverts = reverts;
        }
        Undone::Nothing => {}
    }

    finding.present = true;
    if finding.reasons.is_empty() {
        finding.reasons.push(format!("in {}", short(deployed)));
    }
    // Information, not a caveat: later edits do not make it less deployed.
    finding.changed_after = git::later_commits_touching(repo, &commit, deployed, files);
    finding
}

/// Finds out if a change that is not in the deployed commit reached it as a
/// cherry-picked or rebased copy.
fn find_copy_of(
    repo: &Repo,
    target: &Target,
    commit: &str,
    deployed: &str,
    files: &[String],
) -> Finding {
    let mut finding = Finding::default();

    // A cherry-pick or rebase carries the same change under a different sha.
    let Some(copy) = git::find_copy(repo, commit, deployed) else {
        finding.reasons.push(format!("not in {}", short(deployed)));
        return finding;
    };
    let reverts = if copy.sha.is_empty() {
        let message = "a copy found by its patch only, so its reverts cannot be checked";
        finding.unsure.push(message.into());
        Vec::new()
    } else {
        git::find_revert(repo, &copy.sha, deployed)
    };

    match undone_in_target(repo, target, files, reverts) {
        Undone::All(reverts) => {
            let message = format!(
                "a copy, {}, was reverted by {}",
                copy.sha,
                joined_shas(&reverts)
            );
            finding.reasons.push(message);
            finding.reverts = reverts;
            return finding;
        }
        Undone::Part(reverts) => {
            let message = format!("partly reverted by {}", joined_shas(&reverts));
            finding.conflicts.push(message);
            finding.reverts = reverts;
        }
        Undone::Nothing => {}
    }

    finding.present = true;
    if !copy.sha.is_empty() {
        finding.reasons.push(format!("as a copy, {}", copy.sha));
    }
    finding
}

pub(super) fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}

fn joined_shas(lines: &[CommitLine]) -> String {
    let shas: Vec<&str> = lines.iter().map(|line| line.sha.as_str()).collect();
    shas.join(", ")
}

/// How much of the change inside one target its reverts undo, with the reverts
/// that undo any of it.
enum Undone {
    Nothing,
    Part(Vec<CommitLine>),
    All(Vec<CommitLine>),
}

/// Compares the files the reverts changed with the change's files inside the
/// target. Without the files to compare, a revert counts as undoing everything.
fn undone_in_target(
    repo: &Repo,
    target: &Target,
    files: &[String],
    reverts: Vec<CommitLine>,
) -> Undone {
    if reverts.is_empty() {
        return Undone::Nothing;
    }
    let in_target: Vec<&String> = files
        .iter()
        .filter(|file| target.covers(std::slice::from_ref(*file)))
        .collect();
    if in_target.is_empty() {
        return Undone::All(reverts);
    }

    let mut touching = Vec::new();
    let mut undone: Vec<&String> = Vec::new();
    for revert in reverts {
        // A read that failed is a missed read, so the verdict is marked uncertain.
        let Some(revert_files) = repo.commit_files(&revert.sha) else {
            undone.extend(in_target.iter().copied());
            touching.push(revert);
            continue;
        };
        let hits: Vec<&String> = in_target
            .iter()
            .copied()
            .filter(|file| revert_files.contains(*file))
            .collect();
        if hits.is_empty() {
            continue;
        }
        undone.extend(hits);
        touching.push(revert);
    }

    if touching.is_empty() {
        return Undone::Nothing;
    }
    let all_undone = in_target.iter().all(|file| undone.contains(file));
    if all_undone {
        return Undone::All(touching);
    }
    Undone::Part(touching)
}
