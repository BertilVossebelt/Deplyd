//! Newer runs that did not complete, which may have changed part of a target.

use crate::github::{GitHub, Run};
use crate::workflows::token;

use super::*;

/// Gives every target the newer runs that did not complete after its deploy.
pub fn add_concerns(targets: &mut TargetSet, runs: &[Run], github: &GitHub) {
    let labels: Vec<String> = targets
        .targets
        .iter()
        .map(|target| target.label.clone())
        .collect();
    for index in 0..targets.targets.len() {
        let concerns = concerns_for(&targets.targets[index], runs, &labels, github);
        targets.targets[index].concerns = concerns;
    }
}

/// Newer runs that did not complete, which may have changed part of the environment.
pub fn concerns_for(
    target: &Target,
    runs: &[Run],
    all_labels: &[String],
    github: &GitHub,
) -> Vec<Concern> {
    let target_token = token(&target.label);
    let other_tokens: Vec<String> = all_labels
        .iter()
        .filter(|label| *label != &target.label)
        .map(|label| token(label))
        .collect();

    let mut concerns: Vec<Concern> = Vec::new();

    for run in runs {
        if run.started_at() <= target.run_started_at.as_str() {
            continue;
        }

        let relevant = run.workflow_token.contains(&target_token)
            || run.workflow_file == target.run_workflow_file;
        if !relevant {
            // A workflow naming a different target is that target's problem. One
            // naming neither - a combined deploy - counts for both.
            let mentions_other = other_tokens
                .iter()
                .any(|other| !other.is_empty() && run.workflow_token.contains(other));
            if mentions_other {
                continue;
            }
        }

        // A run whose ref says nothing deploys what its checkout decides.
        let commit = (!run.needs_log).then(|| run.head_sha.clone());
        if !run.completed() {
            // The API reports snake_case states; do not put those in front of a reader.
            concerns.push(Concern {
                run_id: run.id,
                state: run.status.replace('_', " "),
                commit,
            });
        } else if run.conclusion.as_deref() == Some("failure") {
            concerns.push(Concern {
                run_id: run.id,
                state: "failed".into(),
                commit,
            });
        } else if run.conclusion.as_deref() == Some("cancelled") && run_did_anything(run, github) {
            concerns.push(Concern {
                run_id: run.id,
                state: "cancelled part-way".into(),
                commit,
            });
        }
    }

    concerns.sort_by_key(|concern| std::cmp::Reverse(concern.run_id));
    concerns.dedup_by_key(|concern| concern.run_id);
    concerns
}

/// A run cancelled in the queue deployed nothing. One whose jobs had started may have
/// published part of a deploy, which is worth flagging.
fn run_did_anything(run: &Run, github: &GitHub) -> bool {
    github
        .jobs(run.id)
        .iter()
        .any(|job| job.conclusion.as_deref() != Some("skipped") && job.started_at.is_some())
}
