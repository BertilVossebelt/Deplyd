//! The changes pending for a target, and the changes a deploy brought.

use crate::git::Repo;
use crate::github::Cache;
use crate::github::GitHub;
use crate::targets::Target;

use super::*;

/// The changes in a target's scope that the default branch has and the target does
/// not run yet. `None` when there is no default branch to compare against.
pub fn pending(repo: &Repo, target: &Target, author: Option<&str>) -> Option<Vec<Entry>> {
    let range = pending_range(repo, target)?;
    let found = records(
        repo,
        &[&range],
        &target.scope,
        &target.label,
        author,
        ChangeOrder::Commit,
    );
    Some(found.map(|found| merge_records(&found)).unwrap_or_default())
}

/// The pending list with the commits of each pull request merged with a merge
/// commit turned into one row for that pull request.
pub fn group_pending(
    entries: Vec<Entry>,
    repo: &Repo,
    target: &Target,
    sync_branches: &[String],
    github: &GitHub,
    cache: &mut Cache,
) -> Vec<Entry> {
    let Some(range) = pending_range(repo, target) else {
        return entries;
    };
    group_range(entries, repo, &range, sync_branches, github, cache)
}

/// The changes in a target's scope that a deploy brought: in the commit it
/// deployed and not in the one the deploy before it ran. None as the author is everyone.
pub fn deployed_since(
    repo: &Repo,
    previous: &str,
    target: &Target,
    author: Option<&str>,
) -> Vec<Entry> {
    let range = format!("{previous}..{}", target.sha);
    let found = records(
        repo,
        &[&range],
        &target.scope,
        &target.label,
        author,
        ChangeOrder::Commit,
    );
    found.map(|found| merge_records(&found)).unwrap_or_default()
}

/// The deployed list with the commits of each pull request merged with a merge
/// commit turned into one row for that pull request.
pub fn group_deployed(
    entries: Vec<Entry>,
    repo: &Repo,
    previous: &str,
    target: &Target,
    sync_branches: &[String],
    github: &GitHub,
    cache: &mut Cache,
) -> Vec<Entry> {
    let range = format!("{previous}..{}", target.sha);
    group_range(entries, repo, &range, sync_branches, github, cache)
}

fn group_range(
    entries: Vec<Entry>,
    repo: &Repo,
    range: &str,
    sync_branches: &[String],
    github: &GitHub,
    cache: &mut Cache,
) -> Vec<Entry> {
    let Some(since) = oldest(&entries) else {
        return entries;
    };
    let mut merged = merged_pull_requests(repo, range, since, github, cache);
    find_missing_branches(&mut merged, sync_branches, github, cache);
    cache.save();
    group_by_pull_request(entries, merged, sync_branches)
}

fn pending_range(repo: &Repo, target: &Target) -> Option<String> {
    let branch = repo.default_branch()?;
    Some(format!("{}..{}", target.sha, branch))
}

pub(super) fn oldest(entries: &[Entry]) -> Option<i64> {
    entries.iter().map(|entry| entry.when).min()
}
