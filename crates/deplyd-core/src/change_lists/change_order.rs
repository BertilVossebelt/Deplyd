//! The order the change list shows its rows in.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChangeOrder {
    /// By the date of the newest commit in each change.
    #[default]
    Commit,
    /// By when each change landed on the deployed branch.
    Merged,
}

impl FromStr for ChangeOrder {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_lowercase().as_str() {
            "commit" => Ok(Self::Commit),
            "merged" => Ok(Self::Merged),
            _ => {
                let message = format!("The order is commit or merged, not '{value}'.");
                Err(message)
            }
        }
    }
}

impl fmt::Display for ChangeOrder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Commit => "commit",
            Self::Merged => "merged",
        };
        formatter.write_str(name)
    }
}
