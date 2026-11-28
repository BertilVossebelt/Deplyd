//! The only place in deplyd that starts a process or opens a connection.
//!
//! Four layers: dangerous operations are unrepresentable ([`git::Verb`] has no
//! `Push`, the HTTP client takes no method), writing arguments are refused before
//! anything runs, `clippy.toml` keeps `Command` in this crate, and `reqwest` is
//! listed here alone. [`selfcheck`] then runs those refusals in the built binary.
//!
//! [`tidy`] is the one place a file is removed, and it takes only a finished
//! watcher's record or log from deplyd's own directory. [`files`] is the one
//! place a file is moved, and only over its own old version.
//!
//! [`version`] asks a server which commit it runs: a GET with no GitHub token.
//!
//! [`boot`] registers a watch to start at boot, and only when asked to.

pub mod background;
pub mod boot;
pub mod credential;
pub mod files;
pub mod git;
pub mod hook;
pub mod http;
pub mod process;
pub mod selfcheck;
pub mod tidy;
pub mod version;

use std::fmt;

/// A call the gateway refused, carrying enough to explain itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Denied {
    /// What was attempted, rendered for a person.
    pub attempted: String,
    /// Why it was refused.
    pub reason: String,
}

impl Denied {
    pub fn new(attempted: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            attempted: attempted.into(),
            reason: reason.into(),
        }
    }
}

impl fmt::Display for Denied {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Refused: deplyd only performs read operations.\n  Blocked: {}\n  {}",
            self.attempted, self.reason
        )
    }
}

impl std::error::Error for Denied {}
