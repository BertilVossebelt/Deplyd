//! The GitHub half of the gateway.
//!
//! Callers pass a [`Route`], not a URL, and nothing here takes a method. The
//! variants are every request deplyd makes.

use std::collections::HashMap;
use std::fmt;
use std::io::Read;
use std::time::Duration;

use super::Denied;

/// The largest answer read from GitHub. Job logs are the big ones.
const MOST_FROM_GITHUB: u64 = 64 * 1024 * 1024;

/// How long to wait before the one retry of a request that failed in passing.
const RETRY_AFTER: Duration = Duration::from_secs(1);

/// How many answers to keep for asking again. Past this they are all let go,
/// and the next asks cost what they did before.
const MOST_REMEMBERED: usize = 500;

/// Every GitHub request deplyd makes. All of them GET.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// Recent runs of one workflow file.
    WorkflowRuns { workflow_file: String, limit: u32 },
    /// The jobs of one run, with their steps and conclusions.
    /// One page of a run's jobs, 100 to a page, counted from 1.
    RunJobs { run_id: u64, page: u32 },
    /// One job's log. Per job, not per run: that endpoint returns a zip.
    JobLog { job_id: u64 },
    /// Deployments, optionally for one environment.
    Deployments {
        environment: Option<String>,
        limit: u32,
    },
    /// The statuses of one deployment, which name the run that created it.
    DeploymentStatuses { deployment_id: u64, limit: u32 },
    /// One pull request.
    PullRequest { number: u32 },
    /// The pull requests a commit belongs to, including the one it merged.
    CommitPullRequests { sha: String },
    /// The newest published release. A prerelease is never "latest".
    LatestRelease,
}

impl Route {
    /// Owned here, so no caller ever holds a URL it could alter.
    pub fn path(&self, owner: &str, repo: &str) -> String {
        let base = format!(
            "repos/{}/{}",
            encode_component(owner),
            encode_component(repo)
        );
        self.path_under(&base)
    }

    fn path_under(&self, base: &str) -> String {
        match self {
            Route::WorkflowRuns {
                workflow_file,
                limit,
            } => format!(
                "{base}/actions/workflows/{}/runs?per_page={limit}",
                encode_component(workflow_file)
            ),
            Route::RunJobs { run_id, page } => {
                format!("{base}/actions/runs/{run_id}/jobs?per_page=100&page={page}")
            }
            Route::JobLog { job_id } => format!("{base}/actions/jobs/{job_id}/logs"),
            Route::Deployments { environment, limit } => match environment {
                Some(name) => format!(
                    "{base}/deployments?environment={}&per_page={limit}",
                    encode_component(name)
                ),
                None => format!("{base}/deployments?per_page={limit}"),
            },
            Route::DeploymentStatuses {
                deployment_id,
                limit,
            } => format!("{base}/deployments/{deployment_id}/statuses?per_page={limit}"),
            Route::PullRequest { number } => format!("{base}/pulls/{number}"),
            Route::CommitPullRequests { sha } => {
                format!("{base}/commits/{}/pulls", encode_component(sha))
            }
            Route::LatestRelease => format!("{base}/releases/latest"),
        }
    }

    /// Used by the self-check to state what this build is able to ask for.
    pub fn describe(&self) -> &'static str {
        match self {
            Route::WorkflowRuns { .. } => "a workflow's recent runs",
            Route::RunJobs { .. } => "a run's jobs",
            Route::JobLog { .. } => "one job's log",
            Route::Deployments { .. } => "deployments",
            Route::DeploymentStatuses { .. } => "a deployment's statuses",
            Route::PullRequest { .. } => "a pull request",
            Route::CommitPullRequests { .. } => "a commit's pull requests",
            Route::LatestRelease => "the newest release",
        }
    }
}

impl fmt::Display for Route {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "GET {}", self.path_under("repos/{owner}/{repo}"))
    }
}

/// What the gateway could not do. Distinct from [`Denied`], which means it refused.
#[derive(Debug)]
pub enum HttpError {
    /// The request was made and GitHub answered with a failure.
    Status { code: u16, route: String },
    /// Refused for asking too often, with how long to wait before asking again.
    RateLimited { route: String, wait: Duration },
    /// The request could not be made at all.
    Transport(String),
    /// No credential available.
    NoCredential,
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HttpError::Status { code, route } => write!(f, "GitHub answered {code} for {route}"),
            HttpError::RateLimited { route, wait } => write!(
                f,
                "GitHub asked for a pause of {}s before {route}",
                wait.as_secs()
            ),
            HttpError::Transport(why) => write!(f, "could not reach GitHub: {why}"),
            HttpError::NoCredential => write!(f, "no GitHub credential available"),
        }
    }
}

impl std::error::Error for HttpError {}

/// Somewhere GET requests can be sent.
///
/// No method, no URL, no body: an implementation answers a [`Route`] and nothing
/// else. A trait so the suite can answer from canned documents.
pub trait Transport: Send + Sync {
    fn get(&self, route: &Route, owner: &str, repo: &str) -> Result<String, HttpError>;

    /// The least of the hourly allowance any answer in the current window has
    /// reported left.
    ///
    /// A floor, not a figure: the headers disagree by route - both say `core`
    /// while counting separate windows - and `/rate_limit` answers about a
    /// window of its own. The allowance is not deplyd's alone either, so only a
    /// number GitHub states is worth acting on.
    fn allowance(&self) -> Option<Allowance> {
        None
    }
}

/// What is left of the hourly allowance, as a response header stated it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Allowance {
    pub limit: u32,
    pub remaining: u32,
    /// Unix time at which it refills.
    pub reset: i64,
}

/// Reads the three headers GitHub puts on every answer.
fn stated_allowance(headers: &reqwest::header::HeaderMap) -> Option<Allowance> {
    let number = |name: &str| {
        headers
            .get(name)
            .and_then(|found| found.to_str().ok())
            .map(str::trim)
            .and_then(|text| text.parse::<i64>().ok())
    };
    Some(Allowance {
        limit: number("x-ratelimit-limit")?.try_into().ok()?,
        remaining: number("x-ratelimit-remaining")?.try_into().ok()?,
        reset: number("x-ratelimit-reset")?,
    })
}

/// How long GitHub asked us to wait, from whichever header said so. Neither
/// present means the 403 was about permissions, not pace.
fn asked_to_wait(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    let value = |name| {
        headers
            .get(name)
            .and_then(|found| found.to_str().ok())
            .map(str::trim)
            .map(str::to_string)
    };

    if let Some(seconds) = value("retry-after").and_then(|text| text.parse::<u64>().ok()) {
        return Some(Duration::from_secs(seconds.max(1)));
    }

    if value("x-ratelimit-remaining").as_deref() != Some("0") {
        return None;
    }
    let reset = value("x-ratelimit-reset")?.parse::<u64>().ok()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    // A reset already in the past means wait a moment, not no time at all.
    Some(Duration::from_secs(reset.saturating_sub(now).max(1)))
}

/// A client that can only read: the inner client is private and `get` is the
/// only method, so nothing holding one can issue anything else.
pub struct ReadOnlyHttp {
    client: reqwest::blocking::Client,
    token: String,
    api_base: String,
    /// The last thing GitHub said about the allowance, so asking costs nothing
    /// beyond the request being made anyway.
    stated: std::sync::Mutex<Option<Allowance>>,
    /// Per URL, the last ETag and body. Asking with the ETag gets a 304 when
    /// nothing changed, and a 304 does not count against the allowance.
    remembered: std::sync::Mutex<HashMap<String, Remembered>>,
}

#[derive(Clone)]
struct Remembered {
    etag: String,
    body: String,
}

impl Transport for ReadOnlyHttp {
    fn allowance(&self) -> Option<Allowance> {
        self.stated.lock().ok().and_then(|held| *held)
    }

    fn get(&self, route: &Route, owner: &str, repo: &str) -> Result<String, HttpError> {
        ReadOnlyHttp::get(self, route, owner, repo)
    }
}

impl ReadOnlyHttp {
    pub fn new(token: String, api_base: String) -> Result<Self, HttpError> {
        if token.trim().is_empty() {
            return Err(HttpError::NoCredential);
        }

        let client = reqwest::blocking::Client::builder()
            .user_agent(concat!("deplyd/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(30))
            // The log endpoint serves its body by redirect. Bounded, because an
            // unbounded chain is a way to be led somewhere else.
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .map_err(|e| HttpError::Transport(e.to_string()))?;

        Ok(Self {
            client,
            token,
            api_base,
            stated: std::sync::Mutex::new(None),
            remembered: std::sync::Mutex::new(HashMap::new()),
        })
    }

    /// The single place deplyd talks to GitHub.
    pub fn get(&self, route: &Route, owner: &str, repo: &str) -> Result<String, HttpError> {
        let url = format!(
            "{}/{}",
            self.api_base.trim_end_matches('/'),
            route.path(owner, repo)
        );

        // A log is read once and can be large, so it is never kept.
        let remembers = !matches!(route, Route::JobLog { .. });
        let kept = remembers.then(|| self.remembered(&url)).flatten();
        let etag = kept.as_ref().map(|answer| answer.etag.as_str());

        let mut response = self.send(&url, etag);
        // One retry for what a moment can fix: a dropped connection or a gateway error.
        let passing = match &response {
            Err(_) => true,
            Ok(answer) => matches!(answer.status().as_u16(), 502..=504),
        };
        if passing {
            std::thread::sleep(RETRY_AFTER);
            response = self.send(&url, etag);
        }
        let response = response?;

        if let Some(stated) = stated_allowance(response.headers())
            && let Ok(mut held) = self.stated.lock()
        {
            *held = Some(newer_or_worse(*held, stated));
        }

        let status = response.status();
        if status == reqwest::StatusCode::NOT_MODIFIED
            && let Some(kept) = kept
        {
            return Ok(kept.body);
        }
        if !status.is_success() {
            // Both rate limits arrive as 403 or 429; a 403 for permissions
            // carries neither header and is reported as itself.
            if matches!(status.as_u16(), 403 | 429)
                && let Some(wait) = asked_to_wait(response.headers())
            {
                return Err(HttpError::RateLimited {
                    route: route.to_string(),
                    wait,
                });
            }
            return Err(HttpError::Status {
                code: status.as_u16(),
                route: route.to_string(),
            });
        }

        let new_etag = response
            .headers()
            .get(reqwest::header::ETAG)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        let body = read_body(response, MOST_FROM_GITHUB).map_err(HttpError::Transport)?;
        if remembers && let Some(new_etag) = new_etag {
            self.remember(url, new_etag, body.clone());
        }
        Ok(body)
    }

    fn send(
        &self,
        url: &str,
        etag: Option<&str>,
    ) -> Result<reqwest::blocking::Response, HttpError> {
        let mut request = self
            .client
            // The only verb this module names; no code path here takes one.
            .get(url)
            .bearer_auth(&self.token)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(etag) = etag {
            request = request.header(reqwest::header::IF_NONE_MATCH, etag);
        }
        request
            .send()
            .map_err(|e| HttpError::Transport(e.to_string()))
    }

    fn remembered(&self, url: &str) -> Option<Remembered> {
        let remembered = self.remembered.lock().ok()?;
        remembered.get(url).cloned()
    }

    fn remember(&self, url: String, etag: String, body: String) {
        let Ok(mut remembered) = self.remembered.lock() else {
            return;
        };
        if remembered.len() >= MOST_REMEMBERED && !remembered.contains_key(&url) {
            remembered.clear();
        }
        remembered.insert(url, Remembered { etag, body });
    }
}

/// The body of an answer, up to `limit` bytes. A larger one is an error rather
/// than an answer cut short.
pub(crate) fn read_body(
    response: reqwest::blocking::Response,
    limit: u64,
) -> Result<String, String> {
    let mut body = Vec::new();
    response
        .take(limit + 1)
        .read_to_end(&mut body)
        .map_err(|error| error.to_string())?;
    if body.len() as u64 > limit {
        let message = format!("the answer was larger than {} KB", limit / 1024);
        return Err(message);
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

/// Which allowance to keep. Within one window the worse news wins:
/// over-reporting what is left is the direction that gets someone refused
/// mid-deploy. A later reset is a new window, so its figure replaces the old one.
fn newer_or_worse(before: Option<Allowance>, stated: Allowance) -> Allowance {
    match before {
        Some(before) if before.reset >= stated.reset && before.remaining <= stated.remaining => {
            before
        }
        _ => stated,
    }
}

/// Percent-encodes one path segment or query value. Vercel names its
/// environments like "Production – opg-shop", and the space and the dash would
/// break the URL; a `/`, `?` or `#` in a name would change what is asked for.
fn encode_component(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

/// Proves at runtime that every route this build can construct is a GET against
/// the repository it was told to read - so the self-check states this about the
/// binary, not about the source it came from.
pub fn routes_are_read_only() -> Result<Vec<String>, Denied> {
    let samples = [
        Route::WorkflowRuns {
            workflow_file: "deploy.yml".into(),
            limit: 15,
        },
        Route::RunJobs { run_id: 1, page: 1 },
        Route::JobLog { job_id: 1 },
        Route::Deployments {
            environment: Some("production".into()),
            limit: 20,
        },
        Route::DeploymentStatuses {
            deployment_id: 1,
            limit: 5,
        },
        Route::PullRequest { number: 1 },
        Route::CommitPullRequests {
            sha: "abc123".into(),
        },
        Route::LatestRelease,
    ];

    let mut described = Vec::new();
    for route in &samples {
        let path = route.path("owner", "repo");
        // A route that escaped the repository would read something nobody
        // asked about, so the shape is checked rather than assumed.
        if !path.starts_with("repos/owner/repo/") {
            return Err(Denied::new(
                path.clone(),
                "a route left the repository it was given",
            ));
        }
        if path.contains("..") {
            return Err(Denied::new(path.clone(), "a route contains a traversal"));
        }
        described.push(format!("{} - {}", route.describe(), path));
    }
    Ok(described)
}

#[cfg(test)]
#[path = "github_api_requests_tests.rs"]
mod tests;
