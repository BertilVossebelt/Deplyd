//! The commit a job checked out, read from its own log.

use crate::git::Repo;

/// The commit a job checked out, read from its own log. `actions/checkout`
/// prints it alone on a line after the timestamp; anything looser is a guess.
pub struct ResolvedSha {
    pub sha: String,
    pub exact: bool,
    pub warning: String,
    /// The log named several commits, rather than none on a checkout line.
    pub conflict: bool,
}

/// The one question resolving a commit asks of a repository. A trait so the logic
/// above can be tested without building real history.
pub trait CommitLookup {
    fn commit_exists(&self, sha: &str, allow_fetch: bool) -> bool;
}

impl CommitLookup for Repo {
    fn commit_exists(&self, sha: &str, allow_fetch: bool) -> bool {
        Repo::commit_exists(self, sha, allow_fetch)
    }
}

pub fn resolve_checkout_sha(log: &str, repo: &dyn CommitLookup) -> Option<ResolvedSha> {
    let mut bare: Vec<String> = Vec::new();

    for line in log.lines() {
        if line.contains("Download action repository") {
            continue;
        }
        let Some(candidate) = bare_sha_on_line(line) else {
            continue;
        };
        if repo.commit_exists(&candidate, true) && !bare.contains(&candidate) {
            bare.push(candidate);
        }
    }

    if let Some(first) = bare.first() {
        return Some(ResolvedSha {
            sha: first.clone(),
            exact: bare.len() == 1,
            conflict: bare.len() > 1,
            warning: if bare.len() > 1 {
                format!(
                    "the job checked out {} different commits; using the first",
                    bare.len()
                )
            } else {
                String::new()
            },
        });
    }

    // Fall back to any commit named in the log, without fetching: pinned action
    // SHAs and cache keys are forty hex characters too.
    for line in log.lines() {
        if line.contains("Download action repository") {
            continue;
        }
        for candidate in hex_runs(line) {
            if repo.commit_exists(&candidate, false) {
                return Some(ResolvedSha {
                    sha: candidate,
                    exact: false,
                    conflict: false,
                    warning:
                        "no checkout line found for this job; this commit was taken from elsewhere \
                         in the run log"
                            .into(),
                });
            }
        }
    }

    None
}

/// A line whose only content after the timestamp is a forty-character hex string.
fn bare_sha_on_line(line: &str) -> Option<String> {
    // GitHub prefixes "2026-09-25T10:11:12.1234567Z ". Anything before the Z is the
    // timestamp; what follows must be the sha alone.
    let after = match line.find('Z') {
        Some(at) => &line[at + 1..],
        None => line,
    };
    let candidate = after.trim().trim_matches('\'').trim_matches('"');
    is_sha(candidate).then(|| candidate.to_lowercase())
}

fn hex_runs(line: &str) -> Vec<String> {
    let characters: Vec<char> = line.chars().collect();
    let mut found = Vec::new();
    let mut start = 0usize;

    while start < characters.len() {
        if !characters[start].is_ascii_hexdigit() {
            start += 1;
            continue;
        }
        let mut end = start;
        while end < characters.len() && characters[end].is_ascii_hexdigit() {
            end += 1;
        }
        if end - start == 40 {
            found.push(
                characters[start..end]
                    .iter()
                    .collect::<String>()
                    .to_lowercase(),
            );
        }
        start = end;
    }
    found
}

fn is_sha(text: &str) -> bool {
    text.len() == 40 && text.chars().all(|c| c.is_ascii_hexdigit())
}
