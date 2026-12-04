//! Reading pull requests, and the pull request that merged a commit.

use crate::gateway::github_api_requests::Route;

use super::*;

impl GitHub {
    pub fn pull_request(&self, number: u32) -> Option<PullRequest> {
        let body = self.get(&Route::PullRequest { number }).ok()?;
        serde_json::from_str(&body).ok()
    }

    /// Fetches several pull requests at once. One that cannot be read is left out.
    pub fn pull_requests(&self, numbers: &[u32]) -> Vec<PullRequest> {
        let mut found = Vec::new();
        for chunk in numbers.chunks(MAX_IN_FLIGHT) {
            std::thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|number| scope.spawn(move || self.pull_request(*number)))
                    .collect();

                for handle in handles {
                    if let Ok(Some(pull_request)) = handle.join() {
                        found.push(pull_request);
                    }
                }
            });
        }
        found
    }

    /// The pull request a merge commit merged. `None` when GitHub could not be
    /// read, `Some(None)` when it answered and no pull request was merged by it.
    pub fn pull_request_merged_by(&self, merge: &str) -> Option<Option<PullRequest>> {
        let route = Route::CommitPullRequests {
            sha: merge.to_string(),
        };
        let body = self.get(&route).ok()?;
        let pull_requests: Vec<PullRequest> = serde_json::from_str(&body).ok()?;
        // A commit also belongs to every pull request whose branch holds it, so
        // only the one that names it as its merge commit counts.
        let merged_by = pull_requests.into_iter().find(|pull_request| {
            pull_request.merged() && pull_request.merge_commit_sha.as_deref() == Some(merge)
        });
        Some(merged_by)
    }

    /// Asks for several merge commits at once. One that cannot be read is left out.
    pub fn pull_requests_merged_by(&self, merges: &[String]) -> Vec<(String, Option<PullRequest>)> {
        let mut found = Vec::new();
        for chunk in merges.chunks(MAX_IN_FLIGHT) {
            std::thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|merge| {
                        scope.spawn(move || (merge.clone(), self.pull_request_merged_by(merge)))
                    })
                    .collect();

                for handle in handles {
                    if let Ok((merge, Some(answer))) = handle.join() {
                        found.push((merge, answer));
                    }
                }
            });
        }
        found
    }
}
