//! How long a watch runs, how often it looks, and what it waits for.

use crate::command_line;
use crate::terminal;
use std::time::{Duration, Instant};

/// Looking oftener than this spends an hourly allowance fast for very little:
/// a look costs a request per deploy workflow, plus a few for what it finds.
pub(crate) const FASTEST_LOOK: Duration = Duration::from_secs(10);

/// Everything `watch` was asked for, checked before anything is fetched.
pub(crate) struct WatchPlan {
    pub(crate) until: Option<command_line::ChangeToCheck>,
    pub(crate) every: Duration,
    pub(crate) length: Option<Duration>,
}

impl WatchPlan {
    pub(crate) fn read(
        until: Option<command_line::ChangeToCheck>,
        duration: Option<&str>,
        every: Option<&str>,
        kept: Option<u32>,
    ) -> Self {
        let interval = read_interval(every, kept.unwrap_or(60) as u64, "--every");
        if interval < FASTEST_LOOK {
            terminal::stop(
                &format!(
                    "Looking every {}s is faster than deplyd will go.",
                    interval.as_secs()
                ),
                &[
                    format!(
                        "{}s is the floor: a look costs several requests, out of an hourly allowance.",
                        FASTEST_LOOK.as_secs()
                    ),
                    "--every 5m is plenty for watching a deploy you are waiting on.".into(),
                ],
            );
        }

        Self {
            until,
            every: interval,
            length: duration.map(|given| read_interval(Some(given), 0, "--for")),
        }
    }
}

fn read_interval(text: Option<&str>, fallback: u64, flag: &str) -> Duration {
    match text {
        None => Duration::from_secs(fallback),
        Some(given) => match deplyd_core::watching::events_between_looks::parse_duration(given) {
            // Too long to add to the clock is too long to wait.
            Some(duration) if Instant::now().checked_add(duration).is_some() => duration,
            _ => terminal::stop(
                &format!("'{given}' is not a length of time."),
                &[format!("{flag} 30s, {flag} 5m and {flag} 2h all work.")],
            ),
        },
    }
}
