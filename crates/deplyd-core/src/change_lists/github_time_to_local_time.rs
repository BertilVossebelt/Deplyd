//! Turning GitHub's timestamps into the one deplyd prints.
//!
//! Every date on screen has to read in one zone or a column of them cannot be
//! compared. Git is asked for `--date=format-local`; these arrive as UTC.

use jiff::Timestamp;
use jiff::tz::TimeZone;

/// `2026-09-28T19:52:40Z` as `2026-09-28 21:52`, in the reader's zone.
/// `None` for anything that will not parse: a missing date beats a wrong one.
pub fn local_minute(timestamp: &str) -> Option<String> {
    let parsed: Timestamp = timestamp.trim().parse().ok()?;
    let local = parsed.to_zoned_datetime(TimeZone::system());
    Some(local.strftime("%Y-%m-%d %H:%M").to_string())
}

#[cfg(test)]
#[path = "github_time_to_local_time_tests.rs"]
mod tests;
