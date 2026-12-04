//! A call the gateway refused, and how it explains itself.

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
