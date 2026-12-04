//! What GitHub says about runs, jobs, deployments and pull requests. Nothing here
//! builds a URL; every request names a gateway `Route`.

mod github_answers;
mod github_client;
mod read_deployments;
mod read_pull_requests;
mod read_rate_limit;
mod read_runs_and_jobs;
mod remembered_github_facts;

pub use github_answers::*;
pub use github_client::*;
pub use read_deployments::*;
pub use read_rate_limit::*;
pub use remembered_github_facts::*;

#[cfg(test)]
#[path = "github_tests.rs"]
mod tests;
