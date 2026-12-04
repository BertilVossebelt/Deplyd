//! Deciding a whole change: finding the pull request or commit, and combining
//! the verdicts of its targets.

use crate::command_context::Context;
use crate::git::Repo;
use crate::github::{GitHub, PullRequest};
use crate::targets::TargetSet;

use super::*;

/// Decides whether one commit is deployd. The same reasoning as a pull request,
/// minus finding it: no merge state and no number to report.
pub fn commit_report(
    context: &Context,
    repo: &Repo,
    targets: &TargetSet,
    reference: &str,
) -> PullRequestReport {
    let mut report = PullRequestReport {
        change: Change::Commit {
            sha: reference.to_string(),
        },
        number: 0,
        title: String::new(),
        state: String::new(),
        commit: String::new(),
        commit_source: None,
        branch: String::new(),
        environment: context.environment.clone(),
        status: Status::Unknown,
        reasons: Vec::new(),
        files: Vec::new(),
        targets: Vec::new(),
    };

    let Some(sha) = repo.resolve_commit(reference) else {
        report.reasons.push("no such commit in this clone".into());
        return report;
    };

    report.change = Change::Commit { sha: sha.clone() };
    report.commit = sha.clone();
    report.title = repo.subject(&sha).unwrap_or_default();
    let files = repo.commit_files(&sha);
    judge_targets(&mut report, repo, targets, files, &[]);
    report
}

/// Decides whether a pull request is live.
pub fn pull_request_report(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    targets: &TargetSet,
    number: u32,
) -> PullRequestReport {
    let mut report = PullRequestReport {
        change: Change::PullRequest { number },
        number,
        title: String::new(),
        state: String::new(),
        commit: String::new(),
        commit_source: None,
        branch: String::new(),
        environment: context.environment.clone(),
        status: Status::Unknown,
        reasons: Vec::new(),
        files: Vec::new(),
        targets: Vec::new(),
    };

    let Some(found) = find_pull_request(repo, github, number) else {
        report
            .reasons
            .push("no such pull request, or no access to it".into());
        return report;
    };

    report.title = found.title;
    report.state = found.state;
    report.commit = found.sha;
    report.commit_source = Some(found.source);
    report.branch = found.branch;

    if !found.merged || report.commit.is_empty() {
        report.status = Status::NotDeplyd;
        report.reasons.push(not_merged_reason(&report.state));
        return report;
    }

    // A watcher fetches every look, so a commit missing now can be there next time.
    if !repo.commit_exists(&report.commit, true) {
        let message = format!(
            "the merge commit {} is not in this clone: fetch, then run again",
            short(&report.commit)
        );
        report.reasons.push(message);
        return report;
    }

    // A commit matched on its subject may be another change than the one asked about.
    let mut doubts = Vec::new();
    if found.source == CommitSource::SubjectMatch {
        let message = "found by its subject, as GitHub could not be asked";
        report.reasons.push(message.into());
        doubts.push(message.to_string());
    }

    let files = repo.commit_files(&report.commit);
    judge_targets(&mut report, repo, targets, files, &doubts);
    report
}

fn not_merged_reason(state: &str) -> String {
    match state {
        "OPEN" => "not merged, still open".into(),
        "CLOSED" => "closed without merging".into(),
        other => format!("not merged: the state is {other}, with no merge commit"),
    }
}

/// Fills in the verdict of every target covering the change, and the lowest of them
/// as the change's own. Without the change's files every target is judged, as none
/// can be ruled out.
fn judge_targets(
    report: &mut PullRequestReport,
    repo: &Repo,
    targets: &TargetSet,
    files: Option<Vec<String>>,
    change_doubts: &[String],
) {
    let files_known = files.is_some();
    report.files = files.unwrap_or_default();

    for target in &targets.targets {
        if files_known && !target.covers(&report.files) {
            continue;
        }
        let entry = target_verdict(
            repo,
            target,
            &report.commit,
            &report.files,
            files_known,
            change_doubts,
        );
        report.targets.push(entry);
    }

    // A target that was left out has no scope to rule it out with.
    for label in &targets.missing {
        report.targets.push(PullRequestTargetReport {
            label: label.clone(),
            deployed_commit: String::new(),
            status: Status::Unlikely,
            reasons: vec![format!("{label} was not deployed in the runs read")],
            reverts: Vec::new(),
            changed_after: Vec::new(),
            was_live: None,
        });
    }

    for (label, why) in &targets.unreadable {
        report.targets.push(PullRequestTargetReport {
            label: label.clone(),
            deployed_commit: String::new(),
            status: Status::Unknown,
            reasons: vec![why.clone()],
            reverts: Vec::new(),
            changed_after: Vec::new(),
            was_live: None,
        });
    }

    let lowest = report.targets.iter().map(|entry| entry.status).max();
    let Some(lowest) = lowest else {
        report.status = Status::NotCovered;
        report.reasons.push(not_covered_reason(&report.files));
        return;
    };
    report.status = lowest;
}

fn not_covered_reason(files: &[String]) -> String {
    if files.is_empty() {
        return "the change touched no files".into();
    }
    let shown: Vec<&str> = files.iter().take(3).map(String::as_str).collect();
    let mut message = format!("no target deploys {}", shown.join(", "));
    if files.len() > shown.len() {
        message.push_str(&format!(" and {} more", files.len() - shown.len()));
    }
    message
}

struct FoundPullRequest {
    title: String,
    state: String,
    sha: String,
    branch: String,
    merged: bool,
    source: CommitSource,
}

/// The API knows the merge commit whatever the style was, so it is tried first. The
/// fallback only handles squash merges, which carry "(#412)" in the subject.
fn find_pull_request(repo: &Repo, github: &GitHub, number: u32) -> Option<FoundPullRequest> {
    if let Some(found) = github.pull_request(number) {
        return Some(from_api(found));
    }

    let branch = repo.default_branch()?;
    let needle = format!("(#{number})");
    let output = match repo.run(
        crate::gateway::read_only_git::Verb::Log,
        &[
            &branch,
            "--no-merges",
            "--format=%H%x09%s",
            "--fixed-strings",
            &format!("--grep={needle}"),
        ],
    ) {
        Ok(output) if output.ok => output,
        _ => {
            repo.note_missed_read();
            return None;
        }
    };

    // A squash merge ends with the number; a revert of it only quotes it.
    let (sha, subject) = output
        .lines()
        .into_iter()
        .filter_map(|line| line.split_once('\t'))
        .find(|(_, subject)| subject.trim_end().ends_with(&needle))?;
    Some(FoundPullRequest {
        title: subject.to_string(),
        state: "MERGED".to_string(),
        sha: sha.to_string(),
        branch: String::new(),
        merged: true,
        source: CommitSource::SubjectMatch,
    })
}

fn from_api(found: PullRequest) -> FoundPullRequest {
    let merged = found.merged();
    FoundPullRequest {
        title: found.title.clone(),
        // The API says "closed" for a merged pull request; the report has always
        // distinguished the two, and a gate reading `state` should see the difference.
        state: if merged {
            "MERGED".to_string()
        } else {
            found.state.to_uppercase()
        },
        sha: found.merge_commit_sha.clone().unwrap_or_default(),
        branch: found.branch().to_string(),
        merged,
        source: CommitSource::Api,
    }
}
