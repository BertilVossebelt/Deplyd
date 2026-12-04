//! The GitHub client: one place every request goes through, with the answers
//! kept for one look.

use super::*;
use crate::gateway::github_api_requests::{HttpError, Route, Transport};
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::sync::Mutex;

/// How many runs of each workflow to read, unless `lookBack` or `--look-back`
/// says otherwise. Said in the output when it bites, since silence reads as "no
/// such target".
pub const DEFAULT_LOOK_BACK: u32 = 15;

/// The most runs GitHub gives in one answer.
pub const MOST_LOOK_BACK: u32 = 100;

/// How many deployments to walk when matching runs to an environment.
pub const DEPLOYMENTS_PER_ENVIRONMENT: u32 = 20;

/// How many requests may be in flight. Modest on purpose: secondary rate limits
/// punish bursts, and eight is most of the win.
pub const MAX_IN_FLIGHT: usize = 8;

/// GitHub's largest page of a run's jobs.
pub(super) const JOBS_PER_PAGE: usize = 100;

/// GitHub caps a workflow run at 256 jobs per matrix, so ten pages is room to spare.
pub(super) const MAX_JOB_PAGES: u32 = 10;

/// One jobs list and one log per run, however many targets ask for them.
#[derive(Default)]
pub(super) struct Caches {
    pub(super) jobs: HashMap<u64, Vec<Job>>,
    pub(super) logs: HashMap<u64, Option<String>>,
    /// Keyed by run and environment: one run can deploy to several from different
    /// checkouts.
    pub(super) deployment_shas: HashMap<String, String>,
    /// Which environments have already been walked.
    pub(super) deployments_asked: HashMap<String, Vec<u64>>,
    /// Deployments outside Actions, by environment, as runs.
    pub(super) deployment_runs_asked: HashMap<String, Vec<Run>>,
}

pub struct GitHub {
    pub(super) http: Box<dyn Transport>,
    pub(super) owner: String,
    pub(super) repo: String,
    pub(super) caches: Mutex<Caches>,
    /// The longest pause GitHub has asked for and nobody has acted on yet.
    /// Kept apart from the caches, which `forget` empties.
    pub(super) paused: Mutex<Option<std::time::Duration>>,
    /// Set when a listing failed and was handed on as an empty one. Kept apart
    /// from the caches for the same reason.
    pub(super) missed: Mutex<bool>,
    /// Deployments that finished, as runs. Kept across `forget`: their statuses
    /// no longer change, so a watcher need not ask again every look.
    pub(super) settled_deployments: Mutex<HashMap<u64, Run>>,
}

impl GitHub {
    pub fn new(http: Box<dyn Transport>, owner: String, repo: String) -> Self {
        Self {
            http,
            owner,
            repo,
            caches: Mutex::new(Caches::default()),
            paused: Mutex::new(None),
            missed: Mutex::new(false),
            settled_deployments: Mutex::new(HashMap::new()),
        }
    }

    /// How long GitHub asked deplyd to wait, clearing it as it answers. Callers
    /// read a failed request as an empty answer, which is right for one run and
    /// wrong for a loop.
    pub fn rate_limited(&self) -> Option<std::time::Duration> {
        self.paused.lock().ok().and_then(|mut held| held.take())
    }

    /// Whether a listing failed since this was last asked, clearing as it
    /// answers. `rate_limited` covers the refusal GitHub announces; this covers
    /// the rest, which arrive as an empty list and look like a quiet repository.
    pub fn missed_a_read(&self) -> bool {
        self.missed
            .lock()
            .map(|mut held| std::mem::replace(&mut *held, false))
            .unwrap_or(false)
    }

    pub(super) fn note_missed_read(&self) {
        if let Ok(mut held) = self.missed.lock() {
            *held = true;
        }
    }

    /// The body of a GET, or None with the miss remembered when a later look could
    /// get it. A 4xx other than a rate limit is GitHub's answer - an expired log
    /// stays gone - so it is not a missed read.
    pub(super) fn read(&self, route: &Route) -> Option<String> {
        match self.get(route) {
            Ok(body) => Some(body),
            Err(HttpError::Status { code, .. }) if (400..500).contains(&code) => None,
            Err(_) => {
                self.note_missed_read();
                None
            }
        }
    }

    /// Parses a body, remembering a miss when it does not parse: a body cut short
    /// would otherwise read as an empty list.
    pub(super) fn parse<T: DeserializeOwned>(&self, body: &str) -> Option<T> {
        let parsed = serde_json::from_str(body).ok();
        if parsed.is_none() {
            self.note_missed_read();
        }
        parsed
    }

    /// Forgets what it has been told. A watcher asks the same questions on
    /// purpose, and memoised answers would make it blind.
    pub fn forget(&self) {
        if let Ok(mut caches) = self.caches.lock() {
            *caches = Caches::default();
        }
    }

    pub fn slug(&self) -> String {
        format!("{}/{}", self.owner, self.repo)
    }

    pub(super) fn get(&self, route: &Route) -> Result<String, HttpError> {
        let answer = self.http.get(route, &self.owner, &self.repo);
        // The one place every request passes through, and the callers above
        // swallow errors into empty answers.
        if let Err(HttpError::RateLimited { wait, .. }) = &answer
            && let Ok(mut held) = self.paused.lock()
        {
            let longest = held.map_or(*wait, |already| already.max(*wait));
            *held = Some(longest);
        }
        answer
    }
}
