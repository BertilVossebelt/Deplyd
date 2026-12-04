//! The only place in deplyd that starts a process or opens a connection.
//!
//! Four layers: dangerous operations are unrepresentable ([`read_only_git::Verb`] has no
//! `Push`, the HTTP client takes no method), writing arguments are refused before
//! anything runs, `clippy.toml` keeps `Command` in this crate, and `reqwest` is
//! listed here alone. [`check_the_guard`] then runs those refusals in the built binary.
//!
//! [`remove_finished_watcher`] is the one place a file is removed, and it takes only a finished
//! watcher's record or log from deplyd's own directory. [`write_own_files`] is the one
//! place a file is moved, and only over its own old version.
//!
//! [`request_version_endpoint`] asks a server which commit it runs: a GET with no GitHub token.
//!
//! [`start_at_boot`] registers a watch to start at boot, and only when asked to.

pub mod check_the_guard;
pub mod find_github_token;
pub mod github_api_requests;
pub mod read_only_git;
pub mod refused_call;
pub mod remove_finished_watcher;
pub mod request_version_endpoint;
pub mod run_hook_program;
pub mod start_at_boot;
pub mod start_detached;
pub mod wait_for_process;
pub mod write_own_files;

pub use refused_call::Denied;
