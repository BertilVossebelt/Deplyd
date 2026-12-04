//! The verdict as data: the status scale, the reports, and the exit code.

use crate::git::CommitLine;
use serde::Serialize;

/// What is being asked about. Serialised as the kind alone; the number and the
/// commit are already fields of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    PullRequest { number: u32 },
    Commit { sha: String },
}

pub(super) fn is_zero(number: &u32) -> bool {
    *number == 0
}

impl Serialize for Change {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Change::PullRequest { .. } => "pullRequest",
            Change::Commit { .. } => "commit",
        })
    }
}

impl Change {
    pub fn number(&self) -> u32 {
        match self {
            Change::PullRequest { number } => *number,
            Change::Commit { .. } => 0,
        }
    }

    pub fn is_commit(&self) -> bool {
        matches!(self, Change::Commit { .. })
    }
}

/// How a pull request's merge commit was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CommitSource {
    /// From the API, which knows it whatever the merge style was.
    Api,
    /// Matched on a squash-merge subject, the API being unavailable.
    SubjectMatch,
}

/// The outcome, from most to least sure that the change is live. The order is the
/// scale: a change takes the lowest verdict of its targets. These strings are what
/// `--json` emits, so they are stable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// Deplyd, and the server says it runs the deployed commit.
    Verified,
    Deplyd,
    Likely,
    Uncertain,
    Unknown,
    Unlikely,
    NotDeplyd,
    /// Not on the scale: no target deploys a file the change touched.
    NotCovered,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommitReport {
    pub commit: String,
    pub subject: String,
}

impl From<CommitLine> for CommitReport {
    fn from(line: CommitLine) -> Self {
        Self {
            commit: line.sha,
            subject: line.subject,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestTargetReport {
    pub label: String,
    /// Empty for a target that was left out, which has no deployed commit.
    pub deployed_commit: String,
    pub status: Status,
    /// Why it got that status, the one that decided it first.
    pub reasons: Vec<String>,
    pub reverts: Vec<CommitReport>,
    pub changed_after: Vec<CommitReport>,
    /// The deploy before this one, when it had the change and this one does not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub was_live: Option<WasLiveReport>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WasLiveReport {
    pub run_id: u64,
    pub run_url: String,
    pub commit: String,
    pub deployed_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestReport {
    #[serde(rename = "kind")]
    pub change: Change,
    /// Zero for a commit, which has none.
    #[serde(skip_serializing_if = "is_zero")]
    pub number: u32,
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub state: String,
    pub commit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit_source: Option<CommitSource>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub branch: String,
    pub environment: String,
    pub status: Status,
    /// Why the change as a whole got its status, such as not being merged. Empty when
    /// the targets carry the reasons.
    pub reasons: Vec<String>,
    pub files: Vec<String>,
    pub targets: Vec<PullRequestTargetReport>,
}

/// A verdict, not a failure. `2` is left for deplyd not being able to run, and the
/// codes of verdicts that no longer exist are not given out again.
pub fn exit_code(status: Status) -> u8 {
    match status {
        Status::Verified => 0,
        Status::Deplyd => 1,
        Status::NotDeplyd | Status::NotCovered => 3,
        Status::Likely => 7,
        Status::Uncertain => 8,
        Status::Unlikely => 9,
        Status::Unknown => 10,
    }
}

/// What the history says about the change in one deployed commit.
#[derive(Default)]
pub(super) struct Finding {
    pub(super) present: bool,
    pub(super) reasons: Vec<String>,
    /// Signs in the history that disagree, such as a partial revert.
    pub(super) conflicts: Vec<String>,
    /// What the history could not settle about the change itself.
    pub(super) unsure: Vec<String>,
    pub(super) reverts: Vec<CommitLine>,
    pub(super) changed_after: Vec<CommitLine>,
}
