//! An author's commits per target, as rows for the report.

use super::*;
use crate::gateway::read_only_git::Verb;
use crate::git::Repo;
use crate::github::Cache;
use crate::github::GitHub;
use crate::targets::Target;
use std::collections::HashMap;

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
    order: ChangeOrder,
) -> Result<Vec<Record>, NoAuthor> {
    if author.is_some_and(|name| name.trim().is_empty()) {
        return Err(NoAuthor);
    }

    let mut args: Vec<&str> = match order {
        // Without --full-history a path filter follows one side of a merge, which hid
        // everything merged into main from a staging deploy that pulled main in.
        ChangeOrder::Commit => vec!["--no-merges", "--full-history"],
        // The branch's own history: a merged pull request is one row, its merge commit.
        ChangeOrder::Merged => vec!["--first-parent"],
    };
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
    /// For the merged order: the author's commits, to match the merges they came in by.
    pub authored: Vec<Record>,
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

    /// Gives each merge commit row the number, title and author of the pull request
    /// it merged, and keeps only the author's changes, as far back as the page needs.
    pub fn name_merge_rows(
        &mut self,
        repo: &Repo,
        targets: &[Target],
        sync_branches: &[String],
        github: &GitHub,
        cache: &mut Cache,
    ) {
        if self.live.is_empty() {
            return;
        }
        let all = std::mem::take(&mut self.live);
        let wanted = self.skip.saturating_add(self.take);
        let mut window = wanted.clamp(1, all.len());
        let only_authored = self.author.is_some();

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
            cache.save();

            let rows = all[..window].to_vec();
            let named = name_merge_rows(rows, &merged, &self.authored, only_authored);
            // Hidden rows must not count toward a full page.
            let named = hide_sync_pull_requests(named, sync_branches, github, cache);
            let whole = window == all.len();
            if whole || named.len() >= wanted {
                self.partial = !whole;
                self.live = named;
                break;
            }
            window = window.saturating_mul(2).min(all.len());
        }
        self.repage();
    }

    pub(super) fn repage(&mut self) {
        self.page = self
            .live
            .iter()
            .skip(self.skip)
            .take(self.take)
            .cloned()
            .collect();
    }
}

pub fn status(
    repo: &Repo,
    targets: &[Target],
    author: Option<&str>,
    take: usize,
    skip: usize,
    depth: usize,
    order: ChangeOrder,
) -> Result<Status, NoAuthor> {
    let mut all = Vec::new();
    let mut authored = Vec::new();
    let mut reverted: Vec<String> = Vec::new();
    let mut capped = false;
    let limit = format!("-{}", depth.max(1));

    for target in targets {
        // A merge commit's author is whoever merged it, so the merged order matches
        // the author on the commits inside each merge instead.
        let row_author = if order == ChangeOrder::Merged {
            None
        } else {
            author
        };
        let found = records(
            repo,
            &[&limit, &target.sha],
            &target.scope,
            &target.label,
            row_author,
            order,
        )?;
        if order == ChangeOrder::Merged {
            let commits = records(
                repo,
                &[&limit, &target.sha],
                &target.scope,
                &target.label,
                author,
                ChangeOrder::Commit,
            )?;
            authored.extend(commits);
        }
        // Exactly the depth means git stopped because it was told to, not because
        // it ran out. Saying "of 355" then would be a number deplyd made up.
        capped |= found.len() >= depth;
        all.extend(found);
        for sha in crate::git::reverted_commits(repo, &target.sha) {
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
        authored,
    })
}
