//! What deplyd remembers between runs: only facts that cannot change. A completed
//! run is frozen. The run list is never cached, which is how new deploys arrive.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::settings::config_directory;

/// Entries kept per repository before the oldest are dropped.
const MAX_ENTRIES: usize = 2000;
const VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ResolvedSha {
    pub sha: String,
    /// Only exact resolutions are stored; a guess could read differently once the
    /// clone has more history.
    pub warning: String,
}

/// The pull request a merge commit merged, as far as grouping needs it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MergedBy {
    pub number: u32,
    pub title: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Document {
    #[serde(default)]
    version: u32,
    /// job id -> what its checkout resolved to.
    #[serde(default)]
    shas: BTreeMap<String, ResolvedSha>,
    /// Merged pull request number -> the branch it was opened from.
    #[serde(default)]
    pull_request_branches: BTreeMap<String, String>,
    /// Merge commit -> the full shas of the commits it brought in.
    #[serde(default)]
    merge_commits: BTreeMap<String, Vec<String>>,
    /// Merge commit -> the pull request GitHub says it merged, or none.
    #[serde(default)]
    merge_pull_requests: BTreeMap<String, Option<MergedBy>>,
    /// Insertion order, oldest first, for pruning.
    #[serde(default)]
    order: Vec<String>,
}

pub struct Cache {
    path: PathBuf,
    document: Document,
    dirty: bool,
}

impl Cache {
    pub fn open(owner: &str, repo: &str) -> Self {
        let leaf = format!("{owner}-{repo}.json").replace(
            |c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-' && c != '_',
            "-",
        );
        let path = config_directory().join("cache").join(leaf);

        let document = read_document(&path).unwrap_or_default();

        Self {
            path,
            document,
            dirty: false,
        }
    }

    /// A cache at a path of the caller's choosing, for tests.
    pub fn at(path: PathBuf) -> Self {
        let document = read_document(&path).unwrap_or_default();
        Self {
            path,
            document,
            dirty: false,
        }
    }

    /// Nowhere to write, so nothing is kept. Used by tests and by anything that must
    /// not touch the disk.
    pub fn disabled() -> Self {
        Self {
            path: PathBuf::new(),
            document: Document::default(),
            dirty: false,
        }
    }

    pub fn sha_for_job(&self, job_id: u64) -> Option<&ResolvedSha> {
        self.document.shas.get(&job_id.to_string())
    }

    /// Only call for a completed run and an exact resolution.
    pub fn remember_sha(&mut self, job_id: u64, sha: &str, warning: &str) {
        if self.path.as_os_str().is_empty() || sha.is_empty() {
            return;
        }
        let key = job_id.to_string();
        if self.document.shas.contains_key(&key) {
            return;
        }
        self.document.shas.insert(
            key.clone(),
            ResolvedSha {
                sha: sha.to_string(),
                warning: warning.to_string(),
            },
        );
        self.document.order.push(key);
        self.dirty = true;
    }

    pub fn branch_for_pull_request(&self, number: u32) -> Option<&str> {
        self.document
            .pull_request_branches
            .get(&pull_request_key(number))
            .map(String::as_str)
    }

    /// Only call for a merged pull request: an open one can still be closed unmerged.
    pub fn remember_pull_request_branch(&mut self, number: u32, branch: &str) {
        if self.path.as_os_str().is_empty() || branch.is_empty() {
            return;
        }
        let key = pull_request_key(number);
        if self.document.pull_request_branches.contains_key(&key) {
            return;
        }
        self.document
            .pull_request_branches
            .insert(key.clone(), branch.to_string());
        self.document.order.push(key);
        self.dirty = true;
    }

    pub fn commits_for_merge(&self, merge: &str) -> Option<&[String]> {
        self.document
            .merge_commits
            .get(&merge_key(merge))
            .map(Vec::as_slice)
    }

    pub fn remember_merge_commits(&mut self, merge: &str, commits: &[String]) {
        if self.path.as_os_str().is_empty() || commits.is_empty() {
            return;
        }
        let key = merge_key(merge);
        if self.document.merge_commits.contains_key(&key) {
            return;
        }
        self.document
            .merge_commits
            .insert(key.clone(), commits.to_vec());
        self.document.order.push(key);
        self.dirty = true;
    }

    /// `None` when GitHub was never asked about this merge.
    pub fn pull_request_merged_by(&self, merge: &str) -> Option<Option<&MergedBy>> {
        self.document
            .merge_pull_requests
            .get(&merged_by_key(merge))
            .map(Option::as_ref)
    }

    /// Also call when no pull request merged it, so GitHub is not asked again.
    pub fn remember_pull_request_merged_by(&mut self, merge: &str, merged_by: Option<MergedBy>) {
        if self.path.as_os_str().is_empty() {
            return;
        }
        let key = merged_by_key(merge);
        if self.document.merge_pull_requests.contains_key(&key) {
            return;
        }
        self.document
            .merge_pull_requests
            .insert(key.clone(), merged_by);
        self.document.order.push(key);
        self.dirty = true;
    }

    pub fn save(&mut self) {
        if !self.dirty || self.path.as_os_str().is_empty() {
            return;
        }
        self.take_in_saved();
        self.prune();
        self.document.version = VERSION;

        if let Ok(text) = serde_json::to_string(&self.document) {
            let _ = crate::gateway::files::replace_privately(&self.path, text.as_bytes());
        }
        self.dirty = false;
    }

    /// Adds what another process saved since this one opened the file. Every entry
    /// is a fact that cannot change, so keeping both sides is always right.
    fn take_in_saved(&mut self) {
        let Some(saved) = read_document(&self.path) else {
            return;
        };
        let known: HashSet<&String> = saved.order.iter().collect();
        let ours: Vec<String> = self
            .document
            .order
            .iter()
            .filter(|key| !known.contains(key))
            .cloned()
            .collect();
        let mut order = saved.order.clone();
        order.extend(ours);

        for (key, sha) in saved.shas {
            self.document.shas.entry(key).or_insert(sha);
        }
        for (key, branch) in saved.pull_request_branches {
            self.document
                .pull_request_branches
                .entry(key)
                .or_insert(branch);
        }
        for (key, commits) in saved.merge_commits {
            self.document.merge_commits.entry(key).or_insert(commits);
        }
        for (key, merged_by) in saved.merge_pull_requests {
            self.document
                .merge_pull_requests
                .entry(key)
                .or_insert(merged_by);
        }
        self.document.order = order;
    }

    fn prune(&mut self) {
        while self.document.order.len() > MAX_ENTRIES {
            let oldest = self.document.order.remove(0);
            self.document.shas.remove(&oldest);
            self.document.pull_request_branches.remove(&oldest);
            self.document.merge_commits.remove(&oldest);
            self.document.merge_pull_requests.remove(&oldest);
        }
    }

    pub fn len(&self) -> usize {
        self.document.shas.len()
    }

    pub fn is_empty(&self) -> bool {
        self.document.shas.is_empty()
    }
}

fn read_document(path: &Path) -> Option<Document> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<Document>(&text)
        .ok()
        .filter(|document| document.version == VERSION)
}

/// Apart from the job ids in `order`, which are bare numbers too.
fn pull_request_key(number: u32) -> String {
    format!("pr#{number}")
}

fn merge_key(merge: &str) -> String {
    format!("merge#{merge}")
}

fn merged_by_key(merge: &str) -> String {
    format!("merged-by#{merge}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disabled_cache_keeps_nothing() {
        let mut cache = Cache::disabled();
        cache.remember_sha(1, "a".repeat(40).as_str(), "");
        assert!(cache.sha_for_job(1).is_none());
        cache.save();
    }

    #[test]
    fn the_first_answer_for_a_job_wins() {
        let mut cache = Cache::disabled();
        cache.path = std::env::temp_dir().join("deplyd-cache-test-unused.json");
        cache.remember_sha(1, "a", "");
        cache.remember_sha(1, "b", "");
        assert_eq!(cache.sha_for_job(1).map(|r| r.sha.as_str()), Some("a"));
    }

    #[test]
    fn two_processes_saving_keep_what_each_learned() {
        let path =
            std::env::temp_dir().join(format!("deplyd-cache-{}-both.json", std::process::id()));
        let mut first = Cache::at(path.clone());
        let mut second = Cache::at(path.clone());
        first.remember_sha(1, "a", "");
        second.remember_sha(2, "b", "");
        first.save();
        second.save();

        let reopened = Cache::at(path);
        assert_eq!(reopened.sha_for_job(1).map(|r| r.sha.as_str()), Some("a"));
        assert_eq!(reopened.sha_for_job(2).map(|r| r.sha.as_str()), Some("b"));
    }

    #[test]
    fn pruning_drops_the_oldest_first() {
        let mut cache = Cache::disabled();
        cache.path = std::env::temp_dir().join("deplyd-cache-test-unused.json");
        for id in 0..(MAX_ENTRIES as u64 + 10) {
            cache.remember_sha(id, "sha", "");
        }
        cache.prune();
        assert_eq!(cache.len(), MAX_ENTRIES);
        assert!(cache.sha_for_job(0).is_none(), "oldest gone");
        assert!(
            cache.sha_for_job(MAX_ENTRIES as u64 + 9).is_some(),
            "newest kept"
        );
    }
}
