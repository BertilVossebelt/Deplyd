//! A GitHub made of files on disk, for testing the report without a network.
//!
//! `DEPLYD_STUB_DIR` answers the GitHub routes and version endpoints from files. It
//! changes where answers come from, not what may be asked. Release builds ignore it.

use std::path::PathBuf;

use deplyd_core::gateway::http::{HttpError, Route, Transport};
use deplyd_core::gateway::version::Probe;

pub const STUB_VARIABLE: &str = "DEPLYD_STUB_DIR";

pub struct FileTransport {
    directory: PathBuf,
}

impl FileTransport {
    /// Some only when the variable is set to a directory that exists.
    pub fn from_environment() -> Option<Self> {
        if !cfg!(debug_assertions) {
            return None;
        }
        let directory = PathBuf::from(std::env::var_os(STUB_VARIABLE)?);
        directory.is_dir().then_some(Self { directory })
    }

    fn file_for(route: &Route) -> String {
        match route {
            Route::WorkflowRuns { workflow_file, .. } => format!("runs-{workflow_file}.json"),
            Route::RunJobs { run_id, page: 1 } => format!("jobs-{run_id}.json"),
            Route::RunJobs { run_id, page } => format!("jobs-{run_id}-{page}.json"),
            Route::JobLog { job_id } => format!("log-{job_id}.txt"),
            Route::Deployments { environment, .. } => format!(
                "deployments-{}.json",
                environment.clone().unwrap_or_else(|| "all".into())
            ),
            Route::DeploymentStatuses { deployment_id, .. } => {
                format!("statuses-{deployment_id}.json")
            }
            Route::PullRequest { number } => format!("pr-{number}.json"),
            Route::CommitPullRequests { sha } => format!("commit-pulls-{sha}.json"),
            Route::LatestRelease => "latest-release.json".to_string(),
        }
    }
}

/// Version endpoints from the same directory: `version-<host and path>.txt`, with
/// every character that is not a letter or digit as `-`.
pub struct FileProbe {
    directory: PathBuf,
}

impl FileProbe {
    pub fn from_environment() -> Option<Self> {
        if !cfg!(debug_assertions) {
            return None;
        }
        let directory = PathBuf::from(std::env::var_os(STUB_VARIABLE)?);
        directory.is_dir().then_some(Self { directory })
    }
}

impl Probe for FileProbe {
    fn get(&self, url: &str) -> Result<String, String> {
        let address = url.split_once("://").map_or(url, |(_, rest)| rest);
        let name: String = address
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let file = format!("version-{name}.txt");
        std::fs::read_to_string(self.directory.join(&file))
            .map_err(|_| format!("no stub file {file}"))
    }
}

impl Transport for FileTransport {
    fn get(&self, route: &Route, _owner: &str, _repo: &str) -> Result<String, HttpError> {
        // A fixture can say the allowance is spent by leaving this file there.
        // Every answer after a refusal is empty, which reads as "not deployed".
        let refusal = self.directory.join("rate-limited");
        if refusal.is_file() {
            let wait = std::fs::read_to_string(&refusal)
                .ok()
                .and_then(|text| text.trim().parse::<u64>().ok())
                .unwrap_or(60);
            return Err(HttpError::RateLimited {
                route: Self::file_for(route),
                wait: std::time::Duration::from_secs(wait),
            });
        }

        let name = Self::file_for(route);
        std::fs::read_to_string(self.directory.join(&name)).map_err(|_| HttpError::Status {
            code: 404,
            route: name,
        })
    }
}
