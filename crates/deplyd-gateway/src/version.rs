//! The server half of the gateway: one GET to an endpoint the repository's own
//! override names, so deplyd can ask the server which commit it runs.
//!
//! Kept apart from [`crate::http`]: that client carries the GitHub token, and a
//! URL from a config file must never see it.

use std::time::Duration;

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
            .redirect(reqwest::redirect::Policy::limited(3))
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
        response.text().map_err(|error| error.to_string())
    }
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
