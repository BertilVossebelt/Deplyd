//! What GitHub answers about runs, jobs and pull requests.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Run {
    pub id: u64,
    pub created_at: String,
    pub html_url: String,
    pub status: String,
    pub conclusion: Option<String>,
    pub head_sha: String,
    /// The workflow's display name, like "Deploy Production".
    #[serde(default)]
    pub name: String,
    /// The number GitHub shows after the name. Counts per workflow.
    #[serde(default)]
    pub run_number: u64,
    /// Who started the run, or re-ran it.
    #[serde(default)]
    pub triggering_actor: Option<Actor>,
    /// When the run last changed, which for a finished run is when it finished.
    #[serde(default)]
    pub updated_at: String,
    /// When the latest attempt started. A re-run keeps its `created_at` but gets a
    /// new start, so this is what orders runs by when they deployed.
    #[serde(default)]
    pub run_started_at: Option<String>,
    #[serde(default = "first_attempt")]
    pub run_attempt: u64,

    /// Filled in by deplyd, not by GitHub: which workflow file this run came from.
    #[serde(skip)]
    pub workflow_file: String,
    #[serde(skip)]
    pub workflow_token: String,
    #[serde(skip)]
    pub needs_log: bool,
    /// A GitHub Deployment made outside Actions, by Vercel for one, read as a run.
    /// It has no jobs and no log; its id is the deployment's.
    #[serde(skip)]
    pub from_deployment: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Actor {
    pub login: String,
}

fn first_attempt() -> u64 {
    1
}

impl Run {
    pub fn started_at(&self) -> &str {
        self.run_started_at.as_deref().unwrap_or(&self.created_at)
    }

    /// When a finished run finished, or its start when GitHub did not say.
    pub fn finished_at(&self) -> &str {
        if self.updated_at.is_empty() {
            return self.started_at();
        }
        &self.updated_at
    }

    pub fn actor(&self) -> String {
        self.triggering_actor
            .as_ref()
            .map(|actor| actor.login.clone())
            .unwrap_or_default()
    }

    pub fn succeeded(&self) -> bool {
        self.conclusion.as_deref() == Some("success")
    }

    pub fn completed(&self) -> bool {
        self.status == "completed"
    }
}

/// One workflow to ask about, with the caller's position so answers can be put
/// back in order.
#[derive(Debug, Clone)]
pub struct WorkflowRequest {
    pub index: usize,
    pub file: String,
    pub look_back: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Step {
    pub name: String,
    pub conclusion: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Job {
    pub id: u64,
    pub name: String,
    pub conclusion: Option<String>,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub completed_at: Option<String>,
    #[serde(default)]
    pub steps: Vec<Step>,
}

impl Job {
    pub fn succeeded(&self) -> bool {
        self.conclusion.as_deref() == Some("success")
    }

    pub fn was_skipped(&self) -> bool {
        self.conclusion.as_deref() == Some("skipped")
    }

    pub fn skipped_steps(&self) -> Vec<String> {
        self.steps
            .iter()
            .filter(|step| step.conclusion.as_deref() == Some("skipped"))
            .map(|step| step.name.clone())
            .collect()
    }

    /// Steps that failed in a job that still succeeded: `continue-on-error` lets
    /// a failed step through.
    pub fn failed_steps(&self) -> Vec<String> {
        self.steps
            .iter()
            .filter(|step| step.conclusion.as_deref() == Some("failure"))
            .map(|step| step.name.clone())
            .collect()
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PullRequestHead {
    #[serde(rename = "ref")]
    pub reference: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PullRequest {
    pub number: u32,
    pub title: String,
    pub state: String,
    #[serde(default)]
    pub merged_at: Option<String>,
    #[serde(default)]
    pub merge_commit_sha: Option<String>,
    #[serde(default)]
    pub head: Option<PullRequestHead>,
}

impl PullRequest {
    pub fn merged(&self) -> bool {
        self.merged_at.is_some()
    }

    pub fn branch(&self) -> &str {
        self.head.as_ref().map_or("", |head| &head.reference)
    }
}
