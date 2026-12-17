//! Grouping the commits of a pull request merged with a merge commit into one row,
//! and hiding the pull requests of sync branches.

use std::collections::HashMap;

use crate::gateway::read_only_git::Verb;
use crate::git::Repo;
use crate::github::{Cache, MergedBy};
use crate::github::{GitHub, PullRequest};

use super::*;

/// A pull request merged with a merge commit, and the commits it brought in.
pub(super) struct MergedPullRequest {
    number: u32,
    title: String,
    /// Empty when neither the merge subject nor GitHub said which branch it was.
    branch: String,
    /// The merge commit, short like the rows' shas.
    sha: String,
    when: i64,
    /// Full shas, so they stay valid when git starts abbreviating longer.
    commits: Vec<String>,
}

/// A merge commit whose subject names no pull request.
struct UnnamedMerge {
    full: String,
    sha: String,
    when: i64,
}

/// Pull requests merged with a merge commit since a moment. Found by the subject
/// GitHub writes, "Merge pull request #412 from acme/feature" or "Add export (#412)",
/// and by asking GitHub about a merge whose subject names no pull request.
pub(super) fn merged_pull_requests(
    repo: &Repo,
    revision: &str,
    since: i64,
    github: &GitHub,
    cache: &mut Cache,
) -> Vec<MergedPullRequest> {
    // A merge is made after the commits it brings in, so older ones bring in
    // nothing listed.
    let since = format!("--since=@{since}");
    let args = [
        "--merges",
        &since,
        "--format=%H%x09%h%x09%ct%x09%s%x09%b%x1e",
        revision,
    ];
    let output = match repo.run(Verb::Log, &args) {
        Ok(output) if output.ok => output,
        _ => {
            repo.note_missed_read();
            return Vec::new();
        }
    };

    let mut found = Vec::new();
    let mut unnamed = Vec::new();
    for record in output.stdout.split('\x1e') {
        let mut parts = record.trim().splitn(5, '\t');
        let (Some(full), Some(sha), Some(when), Some(subject)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let body = parts.next().unwrap_or_default();
        let (number, title, branch) = if let Some((number, branch)) = parse_merge_subject(subject) {
            let title = body
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or(subject);
            // A merge commit proves the pull request was merged, which the cache asks.
            cache.remember_pull_request_branch(number, &branch);
            (number, title.to_string(), branch)
        } else {
            let (_, title, number) = format_entry(sha, subject);
            let Some(number) = number else {
                unnamed.push(UnnamedMerge {
                    full: full.to_string(),
                    sha: sha.to_string(),
                    when: when.parse().unwrap_or_default(),
                });
                continue;
            };
            let branch = cache.branch_for_pull_request(number).unwrap_or_default();
            (number, title, branch.to_string())
        };

        found.push(MergedPullRequest {
            number,
            title,
            branch,
            sha: sha.to_string(),
            when: when.parse().unwrap_or_default(),
            commits: commits_in_merge(repo, full, cache),
        });
    }

    found.extend(find_unnamed_merges(repo, unnamed, github, cache));
    found
}

/// Asks GitHub which pull request each unnamed merge merged. An answer is kept,
/// none included, so each merge is asked about once.
fn find_unnamed_merges(
    repo: &Repo,
    unnamed: Vec<UnnamedMerge>,
    github: &GitHub,
    cache: &mut Cache,
) -> Vec<MergedPullRequest> {
    let unknown: Vec<String> = unnamed
        .iter()
        .filter(|merge| cache.pull_request_merged_by(&merge.full).is_none())
        .map(|merge| merge.full.clone())
        .collect();
    if !unknown.is_empty() {
        for (merge, answer) in github.pull_requests_merged_by(&unknown) {
            let merged_by = answer.map(|pull_request| {
                cache.remember_pull_request_branch(pull_request.number, pull_request.branch());
                MergedBy {
                    number: pull_request.number,
                    title: pull_request.title,
                }
            });
            cache.remember_pull_request_merged_by(&merge, merged_by);
        }
    }

    let mut found = Vec::new();
    for merge in unnamed {
        let Some(Some(merged_by)) = cache.pull_request_merged_by(&merge.full) else {
            continue;
        };
        let number = merged_by.number;
        let title = merged_by.title.clone();
        let branch = cache.branch_for_pull_request(number).unwrap_or_default();
        found.push(MergedPullRequest {
            number,
            title,
            branch: branch.to_string(),
            sha: merge.sha,
            when: merge.when,
            commits: commits_in_merge(repo, &merge.full, cache),
        });
    }
    found
}

/// Asks GitHub for the branch of each pull request whose merge subject did not
/// name it. Only sync branches need the branch, so without them nothing is asked.
pub(super) fn find_missing_branches(
    merged: &mut [MergedPullRequest],
    sync_branches: &[String],
    github: &GitHub,
    cache: &mut Cache,
) {
    if sync_branches.is_empty() {
        return;
    }

    let mut unknown: Vec<u32> = merged
        .iter()
        .filter(|pull_request| pull_request.branch.is_empty())
        .map(|pull_request| pull_request.number)
        .collect();
    unknown.sort_unstable();
    unknown.dedup();
    if unknown.is_empty() {
        return;
    }

    let found: Vec<PullRequest> = github
        .pull_requests(&unknown)
        .into_iter()
        .filter(PullRequest::merged)
        .collect();
    for pull_request in &found {
        cache.remember_pull_request_branch(pull_request.number, pull_request.branch());
    }
    for pull_request in merged.iter_mut() {
        if !pull_request.branch.is_empty() {
            continue;
        }
        let answer = found
            .iter()
            .find(|answer| answer.number == pull_request.number);
        if let Some(answer) = answer {
            pull_request.branch = answer.branch().to_string();
        }
    }
}

/// "Merge pull request #412 from acme/feature/x" gives 412 and "feature/x".
fn parse_merge_subject(subject: &str) -> Option<(u32, String)> {
    let rest = subject.strip_prefix("Merge pull request #")?;
    let (number, source) = rest.split_once(" from ")?;
    let number = number.trim().parse().ok()?;
    let source = source.trim();
    // The owner comes first; the branch after it can hold slashes of its own.
    let branch = source.split_once('/').map_or(source, |(_, branch)| branch);
    Some((number, branch.to_string()))
}

/// The commits a merge brought in: on its second parent and not on its first.
fn commits_in_merge(repo: &Repo, merge: &str, cache: &mut Cache) -> Vec<String> {
    if let Some(known) = cache.commits_for_merge(merge) {
        return known.to_vec();
    }
    let range = format!("{merge}^1..{merge}^2");
    let output = match repo.run(Verb::Log, &["--no-merges", "--format=%H", &range]) {
        Ok(output) if output.ok => output,
        _ => {
            repo.note_missed_read();
            return Vec::new();
        }
    };
    let commits: Vec<String> = output.lines().into_iter().map(str::to_string).collect();
    cache.remember_merge_commits(merge, &commits);
    commits
}

/// Replaces the rows of commits that came in through a pull request with one row
/// for that pull request, where the newest of them was.
pub(super) fn group_by_pull_request(
    entries: Vec<Entry>,
    mut merged: Vec<MergedPullRequest>,
    sync_branches: &[String],
) -> Vec<Entry> {
    let Some(first) = entries.first() else {
        return entries;
    };
    let length = first.sha.len();

    // Oldest first, and a commit keeps the first pull request it is found in: one
    // merged into another one's branch shows on its own. A sync pull request
    // claims nothing, so the changes it carries keep their own rows. With an
    // unknown branch it could be a sync, so it claims nothing either.
    merged.sort_by_key(|pull_request| pull_request.when);
    let mut owners: HashMap<String, &MergedPullRequest> = HashMap::new();
    for pull_request in &merged {
        if sync_branches.contains(&pull_request.branch) {
            continue;
        }
        if !sync_branches.is_empty() && pull_request.branch.is_empty() {
            continue;
        }
        for commit in &pull_request.commits {
            let short = commit.get(..length).unwrap_or(commit);
            owners.entry(short.to_string()).or_insert(pull_request);
        }
    }

    let mut rows: HashMap<u32, usize> = HashMap::new();
    let mut grouped: Vec<Entry> = Vec::new();
    for entry in entries {
        let Some(pull_request) = owners.get(&entry.sha) else {
            grouped.push(entry);
            continue;
        };
        if let Some(&index) = rows.get(&pull_request.number) {
            if grouped[index].label != entry.label {
                grouped[index].label = "COMBINED".to_string();
            }
            continue;
        }
        rows.insert(pull_request.number, grouped.len());
        grouped.push(Entry {
            id: format!("PR #{}", pull_request.number),
            pull_request: Some(pull_request.number),
            title: pull_request.title.clone(),
            sha: pull_request.sha.clone(),
            ..entry
        });
    }
    grouped
}

/// Puts the pull request's number, title and author on the row of the merge commit
/// that merged it. With `only_authored`, drops rows that hold none of the `authored` commits.
pub(super) fn name_merge_rows(
    entries: Vec<Entry>,
    merged: &[MergedPullRequest],
    authored: &[Record],
    only_authored: bool,
) -> Vec<Entry> {
    let by_merge: HashMap<&str, &MergedPullRequest> = merged
        .iter()
        .map(|pull_request| (pull_request.sha.as_str(), pull_request))
        .collect();
    let by_commit: HashMap<&str, &Record> = authored
        .iter()
        .map(|record| (record.sha.as_str(), record))
        .collect();

    entries
        .into_iter()
        .filter_map(|entry| {
            let Some(pull_request) = by_merge.get(entry.sha.as_str()) else {
                let keep = !only_authored || by_commit.contains_key(entry.sha.as_str());
                return keep.then_some(entry);
            };

            let length = entry.sha.len();
            let newest = pull_request
                .commits
                .iter()
                .filter_map(|commit| by_commit.get(commit.get(..length).unwrap_or(commit)))
                .max_by_key(|record| record.when);
            if only_authored && newest.is_none() {
                return None;
            }

            let author = newest.map_or(entry.author.clone(), |record| record.author.clone());
            Some(Entry {
                id: format!("PR #{}", pull_request.number),
                pull_request: Some(pull_request.number),
                title: pull_request.title.clone(),
                author,
                ..entry
            })
        })
        .collect()
}

/// Leaves out pull requests opened from a sync branch. A squash-merged sync carries
/// other people's changes under one author, and repeats rows already listed.
pub fn hide_sync_pull_requests(
    entries: Vec<Entry>,
    sync_branches: &[String],
    github: &GitHub,
    cache: &mut Cache,
) -> Vec<Entry> {
    if sync_branches.is_empty() {
        return entries;
    }

    let mut unknown: Vec<u32> = entries
        .iter()
        .filter_map(|entry| entry.pull_request)
        .filter(|number| cache.branch_for_pull_request(*number).is_none())
        .collect();
    unknown.sort_unstable();
    unknown.dedup();

    let merged: Vec<PullRequest> = github
        .pull_requests(&unknown)
        .into_iter()
        .filter(PullRequest::merged)
        .collect();
    for pull_request in &merged {
        cache.remember_pull_request_branch(pull_request.number, pull_request.branch());
    }
    cache.save();

    // A pull request that could not be read stays: hiding it would be a guess.
    entries
        .into_iter()
        .filter(|entry| {
            let Some(number) = entry.pull_request else {
                return true;
            };
            let branch = cache.branch_for_pull_request(number).unwrap_or_default();
            !sync_branches.iter().any(|sync| sync == branch)
        })
        .collect()
}
