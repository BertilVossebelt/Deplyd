//! A target: one deploy job and the commit it deployed, and the set of them.

use std::collections::BTreeMap;

/// Where a target's commit came from, which decides how far to trust it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaSource {
    /// The run's own ref, nothing having overridden the checkout.
    RunRef,
    /// `actions/checkout` printed it in the job's log.
    RunLog,
    /// The log was gone or unusable, so this is what the deployment names.
    DeploymentRecord,
    /// A deployment made outside Actions, which names its commit itself.
    Deployment,
}

impl ShaSource {
    pub fn describe(self) -> &'static str {
        match self {
            ShaSource::RunRef => "the run's own ref",
            ShaSource::RunLog => "the run log",
            ShaSource::DeploymentRecord => "the deployment record",
            ShaSource::Deployment => "the deployment",
        }
    }
}

/// What a server's version endpoint said about the commit it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerCommit {
    Matches(String),
    Differs(String),
    /// The endpoint could not be reached, or named no commit. Says why.
    Unreadable(String),
}

#[derive(Debug, Clone)]
pub struct Concern {
    pub run_id: u64,
    pub state: String,
    /// The commit the run was deploying. None when its own ref says nothing, because
    /// the job's checkout decides it.
    pub commit: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Target {
    pub label: String,
    pub job: String,
    pub run_id: u64,
    pub run_url: String,
    pub run_started_at: String,
    /// When it finished deploying: the job's completion, its start if the run is
    /// still going, or the run's start. deplyd is asked when something went
    /// live, which the commit's own date does not answer.
    pub deployed_at: String,
    pub run_workflow_file: String,
    pub sha: String,
    /// False for a guess, or when two records disagree.
    pub sha_is_exact: bool,
    pub sha_source: ShaSource,
    pub sha_warning: String,
    /// The commit is not exact because two readings disagree, rather than because one
    /// was missing.
    pub sha_conflict: bool,
    /// Why a newer run of this target could not be read, so an older run decided its
    /// commit.
    pub stale: Option<String>,
    /// The deployment record independently names the same commit.
    pub corroborated: bool,
    pub skipped: Vec<String>,
    /// Steps that failed in a job that still succeeded.
    pub failed_steps: Vec<String>,
    pub scope: Vec<String>,
    pub concerns: Vec<Concern>,
    /// What the server's version endpoint said, when one is set for this target.
    pub server: Option<ServerCommit>,
}

impl Target {
    /// Whether this target's reading is sound enough to gate on.
    pub fn uncertain(&self) -> bool {
        let server_differs = matches!(self.server, Some(ServerCommit::Differs(_)));
        !self.concerns.is_empty()
            || !self.sha_is_exact
            || !self.failed_steps.is_empty()
            || server_differs
            || self.stale.is_some()
    }

    /// The server runs the commit the GitHub evidence names.
    pub fn verified(&self) -> bool {
        matches!(self.server, Some(ServerCommit::Matches(_)))
    }

    pub fn state(&self) -> &'static str {
        if self.uncertain() {
            "uncertain"
        } else if self.verified() {
            "verified"
        } else {
            "deplyd"
        }
    }

    /// Whether any file is inside what this covers. No scope covers everything.
    pub fn covers(&self, files: &[String]) -> bool {
        if self.scope.is_empty() {
            return true;
        }
        files
            .iter()
            .any(|file| self.scope.iter().any(|scope| is_inside(file, scope)))
    }
}

/// A file in a scope directory, or the scope itself. `./api` from a
/// `working-directory` names the same place as git's `api`.
pub(super) fn is_inside(file: &str, scope: &str) -> bool {
    let scope = scope.trim_start_matches("./").trim_end_matches('/');
    if scope.is_empty() || scope == "." {
        return true;
    }
    let Some(rest) = file.strip_prefix(scope) else {
        return false;
    };
    rest.is_empty() || rest.starts_with('/')
}

/// Targets in job order, plus what was passed over and why, so "nothing found"
/// is never a dead end.
pub struct TargetSet {
    pub targets: Vec<Target>,
    pub ignored_jobs: BTreeMap<String, String>,
    pub runs_examined: usize,
    pub runs_available: usize,
    pub stopped_early: bool,
    /// Targets seen skipped and not found deployed in any run read, so left out.
    pub missing: Vec<String>,
    /// Targets no run of which could be read, with why the newest could not.
    pub unreadable: BTreeMap<String, String>,
}

impl TargetSet {
    pub fn get(&self, label: &str) -> Option<&Target> {
        self.targets.iter().find(|target| target.label == label)
    }

    /// False when the column would say the same thing on every row.
    pub fn labels_are_informative(&self) -> bool {
        self.targets.len() >= 2 && self.targets.iter().any(|target| !target.scope.is_empty())
    }

    pub fn label_width(&self) -> usize {
        self.targets
            .iter()
            .map(|target| target.label.len())
            .max()
            .unwrap_or(0)
            .max(8)
    }
}
