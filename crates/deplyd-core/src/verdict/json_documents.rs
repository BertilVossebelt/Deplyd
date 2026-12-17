//! The documents `--json` prints, beside the verdict itself.

use serde::Serialize;

use crate::command_context::Context;
use crate::targets::{ServerCommit, TargetSet};

use super::*;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConcernReport {
    pub run_id: u64,
    pub state: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetReport {
    pub label: String,
    pub environment: String,
    pub commit: String,
    pub state: String,
    pub exact_commit: bool,
    pub commit_source: String,
    pub corroborated: bool,
    pub scope: Vec<String>,
    pub skipped: Vec<String>,
    pub failed_steps: Vec<String>,
    pub run_id: u64,
    pub run_url: String,
    pub concerns: Vec<ConcernReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<ServerReport>,
    /// Why an older run decided the commit, when the newest could not be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stale: Option<String>,
}

/// What the server's version endpoint said.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerReport {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    pub verified: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

fn server_report(server: &ServerCommit) -> ServerReport {
    match server {
        ServerCommit::Matches(commit) => ServerReport {
            commit: Some(commit.clone()),
            verified: true,
            problem: None,
        },
        ServerCommit::Differs(commit) => ServerReport {
            commit: Some(commit.clone()),
            verified: false,
            problem: None,
        },
        ServerCommit::Unreadable(why) => ServerReport {
            commit: None,
            verified: false,
            problem: Some(why.clone()),
        },
    }
}

pub fn target_reports(context: &Context, targets: &TargetSet) -> Vec<TargetReport> {
    targets
        .targets
        .iter()
        .map(|target| TargetReport {
            label: target.label.clone(),
            environment: context.environment.clone(),
            commit: target.sha.clone(),
            state: target.state().to_string(),
            exact_commit: target.sha_is_exact,
            commit_source: target.sha_source.describe().to_string(),
            corroborated: target.corroborated,
            scope: target.scope.clone(),
            skipped: target.skipped.clone(),
            failed_steps: target.failed_steps.clone(),
            run_id: target.run_id,
            run_url: target.run_url.clone(),
            concerns: target
                .concerns
                .iter()
                .map(|concern| ConcernReport {
                    run_id: concern.run_id,
                    state: concern.state.clone(),
                })
                .collect(),
            server: target.server.as_ref().map(server_report),
            stale: target.stale.clone(),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeReport {
    pub label: String,
    pub author: String,
    pub id: String,
    pub title: String,
    pub commit: String,
    /// The pull request, or the commit when there is none. Empty when the
    /// repository's web address is unknown.
    pub url: String,
    pub reverted: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusJson {
    /// null when the report covers everyone.
    pub author: Option<String>,
    pub environment: String,
    pub targets: Vec<TargetReport>,
    pub changes: Vec<ChangeReport>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunJson {
    pub run_id: u64,
    pub environment: String,
    pub targets: Vec<RunTargetJson>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunTargetJson {
    pub label: String,
    pub commit: String,
    /// deplyd, verified or uncertain, as in `status --json`.
    pub state: String,
    /// null when the deploy before it is not among the recent runs.
    pub previous_commit: Option<String>,
    pub previous_run_id: Option<u64>,
    /// null when there is no previous commit to compare against.
    pub changes: Option<Vec<ChangeReport>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestJson {
    pub change: PullRequestReport,
    pub targets: Vec<TargetReport>,
}
