//! Turning deploy runs into targets: one per deploy job, each with the commit it
//! checked out, what it skipped, and what it covers.

mod ask_server_for_its_commit;
mod find_newer_unfinished_runs;
mod find_newest_deploy_per_target;
mod name_targets;
mod read_commit_from_checkout_log;
mod target;
mod turn_job_into_target;

pub use ask_server_for_its_commit::*;
pub use find_newer_unfinished_runs::*;
pub use find_newest_deploy_per_target::*;
pub use name_targets::*;
pub use read_commit_from_checkout_log::*;
pub use target::*;
pub use turn_job_into_target::*;

#[cfg(test)]
#[path = "target_scope_tests.rs"]
mod tests;
