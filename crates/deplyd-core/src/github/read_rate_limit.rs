//! The rate limit allowance, and the latest release of deplyd.

use serde::Deserialize;

use crate::gateway::github_api_requests::{HttpError, Route};

use super::*;

#[derive(Debug, Clone, Deserialize)]
struct Release {
    tag_name: String,
}

/// The account's hourly allowance for ordinary API reads.
#[derive(Debug, Clone, Copy, serde::Deserialize, serde::Serialize)]
pub struct Quota {
    pub limit: u32,
    pub remaining: u32,
    /// Unix time at which the allowance refills.
    pub reset: i64,
}

impl Quota {
    pub fn used(&self) -> u32 {
        self.limit.saturating_sub(self.remaining)
    }

    /// 0.0 to 1.0. A limit of zero is not a real answer, so it reads as spent.
    pub fn spent(&self) -> f64 {
        if self.limit == 0 {
            return 1.0;
        }
        f64::from(self.used()) / f64::from(self.limit)
    }

    /// How long until it refills, or None once that moment has passed.
    pub fn refills_in(&self) -> Option<std::time::Duration> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs() as i64;
        let left = self.reset - now;
        (left > 0).then(|| std::time::Duration::from_secs(left as u64))
    }
}

impl GitHub {
    /// The tag of the newest published release, for the update check.
    pub fn latest_release(&self) -> Option<String> {
        let body = self.get(&Route::LatestRelease).ok()?;
        let parsed: Release = serde_json::from_str(&body).ok()?;
        Some(parsed.tag_name)
    }

    /// What is left of the hourly allowance, and when it refills. From the
    /// headers of a real request, since `/rate_limit` answers about a window of
    /// its own - 5000 of 5000 while the headers count down properly.
    pub fn quota(&self) -> Result<Quota, HttpError> {
        if self.http.allowance().is_none() {
            // One from each window: asking only one reported thousands left
            // while the other was a hundred and fifty requests further on.
            let _ = self.get(&Route::LatestRelease);
            let _ = self.get(&Route::Deployments {
                environment: None,
                limit: 1,
            });
        }
        let stated = self.http.allowance().ok_or_else(|| {
            HttpError::Transport("GitHub said nothing about the allowance".into())
        })?;

        Ok(Quota {
            limit: stated.limit,
            remaining: stated.remaining,
            reset: stated.reset,
        })
    }
}

#[cfg(test)]
#[path = "read_rate_limit_tests.rs"]
mod quota_tests;
