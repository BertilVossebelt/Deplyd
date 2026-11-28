//! The server half of the gateway: one GET to an endpoint the repository's own
//! override names, so deplyd can ask the server which commit it runs.
//!
//! Kept apart from [`crate::http`]: that client carries the GitHub token, and a
//! URL from a config file must never see it.

use std::time::Duration;

/// A version answer is a commit, perhaps inside a little JSON.
const MOST_FROM_A_SERVER: u64 = 1024 * 1024;

/// Redirects followed before giving up.
const MOST_REDIRECTS: usize = 3;

/// Somewhere a version endpoint can be asked. A trait so the suite can answer
/// from files.
pub trait Probe: Send + Sync {
    fn get(&self, url: &str) -> Result<String, String>;
}

/// GET only, no credential, and nothing but http and https.
pub struct ReadOnlyProbe {
    client: reqwest::blocking::Client,
}

impl ReadOnlyProbe {
    pub fn new() -> Result<Self, String> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(concat!("deplyd/", env!("CARGO_PKG_VERSION")))
            // Short: a watcher asks on every look.
            .timeout(Duration::from_secs(5))
            .redirect(reqwest::redirect::Policy::custom(follow_web_addresses))
            .build()
            .map_err(|error| error.to_string())?;
        Ok(Self { client })
    }
}

impl Probe for ReadOnlyProbe {
    fn get(&self, url: &str) -> Result<String, String> {
        refuse_other_schemes(url)?;

        let response = self
            .client
            .get(url)
            .send()
            .map_err(|error| error.to_string())?;

        let status = response.status();
        if !status.is_success() {
            return Err(format!("the server answered {}", status.as_u16()));
        }
        crate::http::read_body(response, MOST_FROM_A_SERVER)
    }
}

/// Follows a redirect only to another web address, and only a few times.
fn follow_web_addresses(attempt: reqwest::redirect::Attempt) -> reqwest::redirect::Action {
    if attempt.previous().len() > MOST_REDIRECTS {
        return attempt.error(format!("more than {MOST_REDIRECTS} redirects"));
    }
    if let Err(why) = refuse_other_schemes(attempt.url().as_str()) {
        return attempt.error(why);
    }
    attempt.follow()
}

/// Refuses anything that is not a web address, such as `file://`.
pub fn refuse_other_schemes(url: &str) -> Result<(), String> {
    let lower = url.trim().to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return Ok(());
    }
    Err(format!("{url} is not an http or https address"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_addresses_are_asked() {
        assert!(refuse_other_schemes("https://example.com/version").is_ok());
        assert!(refuse_other_schemes("HTTP://example.com/version").is_ok());
        assert!(refuse_other_schemes("file:///etc/passwd").is_err());
        assert!(refuse_other_schemes("ftp://example.com").is_err());
    }
}
