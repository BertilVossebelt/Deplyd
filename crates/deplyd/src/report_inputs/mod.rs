//! What a report needs before it can say anything: the repository, GitHub, the
//! author it is about, and the deploy runs.

pub(crate) mod author_to_report_on;
pub(crate) mod collect_deploy_runs;
pub(crate) mod connect_to_github;
pub(crate) mod open_local_repository;
pub(crate) mod open_server_commit_probe;
pub(crate) mod test_stubs;

pub(crate) use author_to_report_on::*;
pub(crate) use collect_deploy_runs::*;
pub(crate) use connect_to_github::*;
pub(crate) use open_local_repository::*;
pub(crate) use open_server_commit_probe::*;
