//! An author's commits, grouped for the report. Nothing here decides anything.

use std::collections::HashMap;

use crate::cache::{Cache, MergedBy};
use crate::gateway::git::Verb;
use crate::github::{GitHub, PullRequest};
use crate::repo::Repo;
use crate::targets::Target;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub sha: String,
    pub author: String,
    pub when: i64,
    /// Already formatted by git, so deplyd never does calendar arithmetic.
    pub date: String,
    pub subject: String,
    pub label: String,
}

/// How far back to read per target - so a ceiling, not a total.
pub const DEFAULT_DEPTH: usize = 200;

/// One row: a pull request where there is one, a commit where there is not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub when: i64,
    pub author: String,
    pub date: String,
    pub label: String,
    pub sha: String,
    /// "PR #412", or the short sha for a commit pushed straight to a branch.
    pub id: String,
    /// The number behind that id, where there is one, for linking to it.
    pub pull_request: Option<u32>,
    pub title: String,
}

#[derive(Debug)]
pub struct NoAuthor;

impl std::fmt::Display for NoAuthor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "an empty author matches every commit, reporting it as yours"
        )
    }
}

impl std::error::Error for NoAuthor {}

/// Commits reachable from a revision, by one author or by everyone. None is
/// everyone; an empty name is refused, since `--author=''` matches everyone.
pub fn records(
    repo: &Repo,
    revision_args: &[&str],
    scope: &[String],
    label: &str,
    author: Option<&str>,
) -> Result<Vec<Record>, NoAuthor> {
    if author.is_some_and(|name| name.trim().is_empty()) {
        return Err(NoAuthor);
    }

    // Without --full-history a path filter follows one side of a merge, which hid
    // everything merged into main from a staging deploy that pulled main in.
    let mut args: Vec<&str> = vec!["--no-merges", "--full-history"];
    if let Some(name) = author {
        // An author is a name, not a pattern: "Ada [Team]" is an invalid regex,
        // and git failing read as "no changes".
        args.push("--fixed-strings");
        args.push("--author");
        args.push(name);
    }
    args.extend_from_slice(&[
        // The name last but one: a subject can hold anything, so it stays the
        // final field and takes whatever tabs are left.
        "--format=%h%x09%ct%x09%cd%x09%an%x09%s",
        // format-local, not format: github.com records UTC and a commit made
        // here records its own offset, which puts the column out of order.
        "--date=format-local:%Y-%m-%d %H:%M",
    ]);
    args.extend_from_slice(revision_args);
    if !scope.is_empty() {
        args.push("--");
        for path in scope {
            args.push(path);
        }
    }

    let output = match repo.run(Verb::Log, &args) {
        Ok(output) if output.ok => output,
        _ => {
            repo.note_missed_read();
            return Ok(Vec::new());
        }
    };

    Ok(output
        .lines()
        .into_iter()
        .filter_map(|line| {
            let mut parts = line.splitn(5, '\t');
            let sha = parts.next()?.trim().to_string();
            let when = parts.next()?.trim().parse().ok()?;
            let date = parts.next()?.trim().to_string();
            let author = parts.next()?.trim().to_string();
            let subject = parts.next()?.trim().to_string();
            Some(Record {
                sha,
                author,
                when,
                date,
                subject,
                label: label.to_string(),
            })
        })
        .collect())
}

/// Collapses records for the same commit across targets, newest first. A commit in
/// two scopes is one change labelled COMBINED, not two rows.
pub fn merge_records(records: &[Record]) -> Vec<Entry> {
    // An index rather than a scan of what is already grouped: that was a
    // comparison per record per record.
    let mut first_seen: HashMap<&str, usize> = HashMap::new();
    let mut grouped: Vec<(String, Vec<&Record>)> = Vec::new();

    for record in records {
        match first_seen.get(record.sha.as_str()) {
            Some(&index) => grouped[index].1.push(record),
            None => {
                first_seen.insert(&record.sha, grouped.len());
                grouped.push((record.sha.clone(), vec![record]));
            }
        }
    }

    let mut entries: Vec<Entry> = grouped
        .into_iter()
        .map(|(sha, group)| {
            let first = group[0];
            let mut labels: Vec<&str> = Vec::new();
            for record in &group {
                if !labels.contains(&record.label.as_str()) {
                    labels.push(&record.label);
                }
            }
            let label = if labels.len() > 1 {
                "COMBINED".to_string()
            } else {
                labels.first().map(|l| (*l).to_string()).unwrap_or_default()
            };

            let (id, title, pull_request) = format_entry(&sha, &first.subject);
            Entry {
                when: first.when,
                author: first.author.clone(),
                date: first.date.clone(),
                label,
                sha,
                id,
                pull_request,
                title,
            }
        })
        .collect();

    entries.sort_by_key(|entry| std::cmp::Reverse(entry.when));
    entries
}

/// Splits a subject into an identifier and a title, so the caller can line the
/// columns up: a short sha and a pull request number are different widths.
pub fn format_entry(sha: &str, subject: &str) -> (String, String, Option<u32>) {
    let trimmed = subject.trim_end();
    if trimmed.ends_with(')')
        && let Some(open) = trimmed.rfind("(#")
    {
        let inner = &trimmed[open + 2..trimmed.len() - 1];
        if let Ok(number) = inner.parse::<u32>() {
            return (
                format!("PR #{number}"),
                trimmed[..open].trim_end().to_string(),
                Some(number),
            );
        }
    }
    (sha.to_string(), trimmed.to_string(), None)
}

pub fn entry_width(entries: &[Entry]) -> usize {
    entries
        .iter()
        .map(|entry| entry.id.len())
        .max()
        .unwrap_or(0)
}

/// Everything the status report needs, worked out before anything prints.
pub struct Status {
    /// None when the report covers everyone.
    pub author: Option<String>,
    /// A target filled its depth, so there is probably older history unread and
    /// the total below is a floor, not a count.
    pub capped: bool,
    /// Grouping stopped once the page was full, so `live` ends early and its
    /// length is a floor too.
    pub partial: bool,
    pub live: Vec<Entry>,
    pub page: Vec<Entry>,
    pub reverted: Vec<String>,
    pub skip: usize,
    pub take: usize,
}

impl Status {
    /// Leaves out pull requests from a sync branch, then pages what is left.
    pub fn hide_sync_pull_requests(
        &mut self,
        sync_branches: &[String],
        github: &GitHub,
        cache: &mut Cache,
    ) {
        let live = std::mem::take(&mut self.live);
        self.live = hide_sync_pull_requests(live, sync_branches, github, cache);
        self.repage();
    }

    /// Turns the commits of each pull request merged with a merge commit into one
    /// row for that pull request, as far back as the page needs, then pages it.
    pub fn group_merged_pull_requests(
        &mut self,
        repo: &Repo,
        targets: &[Target],
        sync_branches: &[String],
        github: &GitHub,
        cache: &mut Cache,
    ) {
        // Nothing listed is nothing to group, and no limit would walk every merge.
        if self.live.is_empty() {
            return;
        }
        let all = std::mem::take(&mut self.live);
        let wanted = self.skip.saturating_add(self.take);
        let mut window = wanted.clamp(1, all.len());

        loop {
            // Newest first, so the last row in the window is its oldest.
            let since = all[window - 1].when;
            let mut merged = Vec::new();
            for target in targets {
                merged.extend(merged_pull_requests(
                    repo,
                    &target.sha,
                    since,
                    github,
                    cache,
                ));
            }
            find_missing_branches(&mut merged, sync_branches, github, cache);
            cache.save();

            // A merge comes after its commits, so every row from `since` on found
            // its merge. Older rows may still belong to a merge not read.
            let grouped: Vec<Entry> = group_by_pull_request(all.clone(), merged, sync_branches)
                .into_iter()
                .filter(|entry| entry.when >= since)
                .collect();
            // Hidden rows must not count toward a full page.
            let grouped = hide_sync_pull_requests(grouped, sync_branches, github, cache);
            let whole = window == all.len();
            if whole || grouped.len() >= wanted {
                self.partial = !whole;
                self.live = grouped;
                break;
            }
            window = window.saturating_mul(2).min(all.len());
        }
        self.repage();
    }

    fn repage(&mut self) {
        self.page = self
            .live
            .iter()
            .skip(self.skip)
            .take(self.take)
            .cloned()
            .collect();
    }
}

/// A pull request merged with a merge commit, and the commits it brought in.
struct MergedPullRequest {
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

/// The changes in a target's scope that the default branch has and the target does
/// not run yet. `None` when there is no default branch to compare against.
pub fn pending(repo: &Repo, target: &Target, author: Option<&str>) -> Option<Vec<Entry>> {
    let range = pending_range(repo, target)?;
    let found = records(repo, &[&range], &target.scope, &target.label, author);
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
/// deployed and not in the one the deploy before it ran.
pub fn deployed_since(repo: &Repo, previous: &str, target: &Target) -> Vec<Entry> {
    let range = format!("{previous}..{}", target.sha);
    let found = records(repo, &[&range], &target.scope, &target.label, None);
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

fn oldest(entries: &[Entry]) -> Option<i64> {
    entries.iter().map(|entry| entry.when).min()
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
fn merged_pull_requests(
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
fn find_missing_branches(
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
fn group_by_pull_request(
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

pub fn status(
    repo: &Repo,
    targets: &[Target],
    author: Option<&str>,
    take: usize,
    skip: usize,
    depth: usize,
) -> Result<Status, NoAuthor> {
    let mut all = Vec::new();
    let mut reverted: Vec<String> = Vec::new();
    let mut capped = false;
    let limit = format!("-{}", depth.max(1));

    for target in targets {
        let found = records(
            repo,
            &[&limit, &target.sha],
            &target.scope,
            &target.label,
            author,
        )?;
        // Exactly the depth means git stopped because it was told to, not because
        // it ran out. Saying "of 355" then would be a number deplyd made up.
        capped |= found.len() >= depth;
        all.extend(found);
        for sha in crate::history::reverted_commits(repo, &target.sha) {
            if !reverted.contains(&sha) {
                reverted.push(sha);
            }
        }
    }

    let live = merge_records(&all);
    let page: Vec<Entry> = live.iter().skip(skip).take(take).cloned().collect();

    Ok(Status {
        author: author.map(str::to_string),
        capped,
        partial: false,
        live,
        page,
        reverted,
        skip,
        take,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_squash_merged_commit_shows_its_pull_request() {
        let (id, title, number) = format_entry("a1b2c3d", "feat: add export (#412)");
        assert_eq!(id, "PR #412");
        assert_eq!(title, "feat: add export");
        assert_eq!(number, Some(412));
    }

    #[test]
    fn a_commit_with_no_pull_request_shows_its_sha() {
        let (id, title, number) = format_entry("a1b2c3d", "hotfix straight to main");
        assert_eq!(id, "a1b2c3d");
        assert_eq!(title, "hotfix straight to main");
        assert_eq!(
            number, None,
            "a plain commit has no pull request to link to"
        );
    }

    #[test]
    fn a_trailing_parenthesis_that_is_not_a_number_is_left_alone() {
        let (id, _, _) = format_entry("a1b2c3d", "tidy up (see #412)");
        assert_eq!(id, "a1b2c3d");
    }

    #[test]
    fn a_commit_in_two_targets_is_one_row_labelled_combined() {
        let records = vec![
            Record {
                sha: "aaa".into(),
                author: "Ada".into(),
                when: 200,
                date: "2026-01-02 10:00".into(),
                subject: "shared change".into(),
                label: "API".into(),
            },
            Record {
                sha: "aaa".into(),
                author: "Ada".into(),
                when: 200,
                date: "2026-01-02 10:00".into(),
                subject: "shared change".into(),
                label: "WEB".into(),
            },
            Record {
                sha: "bbb".into(),
                author: "Grace".into(),
                when: 100,
                date: "2026-01-01 09:00".into(),
                subject: "api only".into(),
                label: "API".into(),
            },
        ];

        let merged = merge_records(&records);
        assert_eq!(
            merged.len(),
            2,
            "the shared commit should collapse to one row"
        );
        assert_eq!(merged[0].label, "COMBINED");
        assert_eq!(merged[0].sha, "aaa");
        assert_eq!(merged[1].label, "API", "newest first");
    }

    #[test]
    fn grouping_holds_up_when_the_same_commit_is_far_apart() {
        // Two records for one commit with a thousand between them.
        let mut records = Vec::new();
        records.push(record("same", 1_000, "API"));
        for index in 0..1_000 {
            records.push(record(&format!("c{index}"), 500 - index, "API"));
        }
        records.push(record("same", 1_000, "WEB"));

        let merged = merge_records(&records);
        assert_eq!(merged.len(), 1_001, "one row per commit");
        assert_eq!(merged[0].sha, "same", "newest first");
        assert_eq!(merged[0].label, "COMBINED", "both targets, one row");
    }

    fn record(sha: &str, when: i64, label: &str) -> Record {
        Record {
            sha: sha.into(),
            author: "Ada".into(),
            when,
            date: "2026-01-02 10:00".into(),
            subject: format!("change {sha}"),
            label: label.into(),
        }
    }

    #[test]
    fn an_empty_list_has_no_oldest_moment() {
        assert_eq!(oldest(&[]), None);
    }
}
