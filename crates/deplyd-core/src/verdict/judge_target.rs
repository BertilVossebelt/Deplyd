//! Deciding one target's verdict: is the change in its deployed commit, and does
//! any doubt lower that answer.

use crate::git::Repo;
use crate::targets::{ServerCommit, Target};

use super::*;

/// Decides one target's verdict: whether the change is in its deployed commit,
/// lowered by any doubt about that answer.
pub(super) fn target_verdict(
    repo: &Repo,
    target: &Target,
    commit: &str,
    files: &[String],
    files_known: bool,
    change_doubts: &[String],
) -> PullRequestTargetReport {
    let misses = repo.missed_reads();
    let finding = find_change(repo, target, commit, &target.sha, files);
    let present = finding.present;

    let mut conflicts = finding.conflicts;
    let mut commit_doubts: Vec<String> = Vec::new();
    let mut change_unsure = finding.unsure;
    change_unsure.extend(change_doubts.iter().cloned());
    if !present && !files_known {
        let message = "the change's files could not be read, so it may be outside this target";
        change_unsure.push(message.into());
    }

    // Doubts about the deployed commit itself.
    if !target.sha_is_exact && target.sha_conflict {
        conflicts.push(target.sha_warning.clone());
    } else if !target.sha_is_exact {
        commit_doubts.push(target.sha_warning.clone());
    }
    if let Some(stale) = &target.stale {
        commit_doubts.push(stale.clone());
    }

    // These only cast doubt when they disagree with the deployed commit about the change.
    if present {
        for step in &target.failed_steps {
            conflicts.push(format!("step {step} failed"));
        }
    }
    for concern in &target.concerns {
        if !agrees(
            repo,
            target,
            commit,
            concern.commit.as_deref(),
            files,
            present,
        ) {
            conflicts.push(format!("run {} {}", concern.run_id, concern.state));
        }
    }

    let mut confirmed = false;
    let mut server_reasons = Vec::new();
    match &target.server {
        Some(ServerCommit::Matches(server)) => {
            confirmed = true;
            server_reasons.push(format!("the server runs {server}"));
        }
        Some(ServerCommit::Differs(server)) => {
            let message = format!("the server runs {server}");
            if agrees(repo, target, commit, Some(server), files, present) {
                server_reasons.push(message);
            } else {
                conflicts.push(message);
            }
        }
        Some(ServerCommit::Unreadable(why)) => {
            server_reasons.push(format!("the server could not be read: {why}"));
        }
        None => {}
    }

    // A server on the deployed commit settles which commit was deployed.
    let unsure = !change_unsure.is_empty() || (!commit_doubts.is_empty() && !confirmed);
    let failed_read = repo.missed_reads() > misses;
    let status = if failed_read {
        Status::Unknown
    } else if !conflicts.is_empty() {
        Status::Uncertain
    } else if unsure && present {
        Status::Likely
    } else if unsure {
        Status::Unlikely
    } else if present && confirmed {
        Status::Verified
    } else if present {
        Status::Deplyd
    } else {
        Status::NotDeplyd
    };

    // What decided the status comes first.
    let mut reasons = Vec::new();
    if failed_read {
        reasons.push("git could not answer, so this target could not be judged".to_string());
    }
    reasons.extend(conflicts);
    reasons.extend(commit_doubts);
    reasons.extend(change_unsure);
    reasons.extend(finding.reasons);
    reasons.extend(server_reasons);

    PullRequestTargetReport {
        label: target.label.clone(),
        deployed_commit: target.sha.clone(),
        status,
        reasons,
        reverts: finding
            .reverts
            .into_iter()
            .map(CommitReport::from)
            .collect(),
        changed_after: finding
            .changed_after
            .into_iter()
            .map(CommitReport::from)
            .collect(),
        was_live: None,
    }
}

/// Whether another commit, such as the one a newer run or the server has, gives the
/// same answer about the change. A commit this clone does not have cannot agree.
fn agrees(
    repo: &Repo,
    target: &Target,
    change: &str,
    other: Option<&str>,
    files: &[String],
    present: bool,
) -> bool {
    let Some(other) = other.and_then(|sha| repo.resolve_commit(sha)) else {
        return false;
    };
    let finding = find_change(repo, target, change, &other, files);
    finding.present == present
}
