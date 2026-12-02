//! What became of a commit after it merged. Ancestry says it was included; it does
//! not say the change survived, because a revert is an ancestor too.

use crate::gateway::git::Verb;
use crate::repo::Repo;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitLine {
    pub sha: String,
    pub subject: String,
}

fn parse_lines(output: &crate::repo::Output) -> Vec<CommitLine> {
    output
        .lines()
        .into_iter()
        .filter_map(|line| {
            let (sha, subject) = line.split_once('\t')?;
            Some(CommitLine {
                sha: sha.trim().to_string(),
                subject: subject.trim().to_string(),
            })
        })
        .collect()
}

/// Commits between the two that undo it and are still in effect at `deployed`.
pub fn find_revert(repo: &Repo, commit: &str, deployed: &str) -> Vec<CommitLine> {
    let mut reverts = find_direct_reverts(repo, commit, deployed);
    if reverts.is_empty() {
        reverts = find_merge_reverts(repo, commit, deployed);
    }
    // A revert that was itself reverted put the change back.
    reverts
        .into_iter()
        .filter(|revert| find_revert(repo, &revert.sha, deployed).is_empty())
        .collect()
}

/// Commits between the two that undo it. Both git and GitHub write "This reverts
/// commit <sha>."; a hand-written one may only say so in the subject.
fn find_direct_reverts(repo: &Repo, commit: &str, deployed: &str) -> Vec<CommitLine> {
    let range = format!("{commit}..{deployed}");
    let needle = format!("This reverts commit {commit}");

    let found = match repo.run(
        Verb::Log,
        &[
            &range,
            "--format=%h%x09%s",
            "--fixed-strings",
            &format!("--grep={needle}"),
        ],
    ) {
        Ok(output) if output.ok => parse_lines(&output),
        _ => {
            repo.note_missed_read();
            Vec::new()
        }
    };
    if !found.is_empty() {
        return found;
    }

    let Some(subject) = repo.subject(commit) else {
        repo.note_missed_read();
        return Vec::new();
    };
    // "feat: add export (#412)" and its revert share the words, not the PR number.
    let quoted = strip_pr_suffix(&subject);
    if quoted.is_empty() {
        return Vec::new();
    }

    let output = match repo.run(
        Verb::Log,
        &[
            &range,
            "--format=%h%x09%s",
            "--fixed-strings",
            &format!("--grep=Revert \"{quoted}"),
        ],
    ) {
        Ok(output) if output.ok => output,
        _ => {
            repo.note_missed_read();
            return Vec::new();
        }
    };
    parse_lines(&output)
        .into_iter()
        .filter(|line| reverts_subject(&line.subject, &quoted))
        .collect()
}

/// Commits between the two that undo a merge that brought it in. `git revert -m 1`
/// names the merge, not the commits the merged branch held.
fn find_merge_reverts(repo: &Repo, commit: &str, deployed: &str) -> Vec<CommitLine> {
    let range = format!("{commit}..{deployed}");
    let output = match repo.run(
        Verb::Log,
        &[
            &range,
            "--format=%x1e%h%x09%s%n%b",
            "--fixed-strings",
            "--grep=This reverts commit",
        ],
    ) {
        Ok(output) if output.ok => output,
        _ => {
            repo.note_missed_read();
            return Vec::new();
        }
    };

    // Each revert, with the commits it names.
    let mut reverts: Vec<(CommitLine, Vec<String>)> = Vec::new();
    for record in output.stdout.split('\x1e') {
        let Some((head, body)) = record.split_once('\n') else {
            continue;
        };
        let Some((sha, subject)) = head.split_once('\t') else {
            continue;
        };
        let line = CommitLine {
            sha: sha.trim().to_string(),
            subject: subject.trim().to_string(),
        };
        reverts.push((line, body.lines().filter_map(reverted_sha).collect()));
    }

    let named: Vec<String> = reverts
        .iter()
        .flat_map(|(_, shas)| shas.iter().cloned())
        .collect();
    let bringing_merges: Vec<String> = merges_among(repo, &named)
        .into_iter()
        .filter(|(merge, first_parent)| {
            repo.is_ancestor(commit, merge) && !repo.is_ancestor(commit, first_parent)
        })
        .map(|(merge, _)| merge)
        .collect();

    reverts
        .into_iter()
        .filter(|(_, shas)| {
            shas.iter().any(|sha| {
                bringing_merges
                    .iter()
                    .any(|merge| merge.starts_with(sha.as_str()))
            })
        })
        .map(|(line, _)| line)
        .collect()
}

/// The merges among the commits, each with its first parent. Commits missing
/// from the clone are left out, as a hand-written revert may name anything.
fn merges_among(repo: &Repo, shas: &[String]) -> Vec<(String, String)> {
    if shas.is_empty() {
        return Vec::new();
    }
    let mut args = vec![
        "--no-walk",
        "--min-parents=2",
        "--parents",
        "--ignore-missing",
    ];
    args.extend(shas.iter().map(String::as_str));
    let output = match repo.run(Verb::RevList, &args) {
        Ok(output) if output.ok => output,
        _ => {
            repo.note_missed_read();
            return Vec::new();
        }
    };
    output
        .lines()
        .into_iter()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            Some((parts.next()?.to_string(), parts.next()?.to_string()))
        })
        .collect()
}

/// The commits a merge brought in: reachable from it, not from its first parent.
fn commits_brought_in(repo: &Repo, merge: &str, first_parent: &str) -> Vec<String> {
    let range = format!("{first_parent}..{merge}");
    match repo.run(Verb::RevList, &[&range]) {
        Ok(output) if output.ok => output.lines().into_iter().map(str::to_string).collect(),
        _ => {
            repo.note_missed_read();
            Vec::new()
        }
    }
}

/// The subject git and GitHub give a revert: `Revert "<subject>"`, which GitHub
/// may follow with the revert's own pull request number.
fn reverts_subject(subject: &str, quoted: &str) -> bool {
    let Some(rest) = subject.strip_prefix("Revert \"") else {
        return false;
    };
    let Some(after) = rest.strip_prefix(quoted) else {
        return false;
    };
    after.starts_with('"') || after.starts_with(" (#")
}

fn strip_pr_suffix(subject: &str) -> String {
    let trimmed = subject.trim_end();
    let Some(open) = trimmed.rfind(" (#") else {
        return trimmed.to_string();
    };
    if !trimmed.ends_with(')') {
        return trimmed.to_string();
    }
    let inner = &trimmed[open + 3..trimmed.len() - 1];
    if inner.chars().all(|c| c.is_ascii_digit()) && !inner.is_empty() {
        return trimmed[..open].trim_end().to_string();
    }
    trimmed.to_string()
}

/// The first commit after it that touched the same files. File level, because
/// `git log -L` resolves against the end of the range, not the start.
pub fn later_commits_touching(
    repo: &Repo,
    commit: &str,
    deployed: &str,
    paths: &[String],
) -> Vec<CommitLine> {
    let range = format!("{commit}..{deployed}");
    let mut args: Vec<&str> = vec![&range, "--no-merges", "--format=%h%x09%s"];
    if !paths.is_empty() {
        args.push("--");
        for path in paths {
            args.push(path);
        }
    }

    let Ok(output) = repo.run(Verb::Log, &args) else {
        return Vec::new();
    };
    let commits = parse_lines(&output);
    // log is newest first, so the earliest is last.
    commits.last().cloned().into_iter().collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    pub sha: String,
    pub subject: String,
    /// Worth showing: a recorded cherry-pick is exact, an equivalent patch is
    /// inference.
    pub how: &'static str,
}

/// Whether the same change reached `deployed` under a different sha.
pub fn find_copy(repo: &Repo, commit: &str, deployed: &str) -> Option<Copy> {
    // A recorded cherry-pick names its origin in the message. Exact, so first.
    let trailer = format!("(cherry picked from commit {commit}");
    if let Ok(output) = repo.run(
        Verb::Log,
        &[
            deployed,
            "--format=%h%x09%s",
            "--fixed-strings",
            &format!("--grep={trailer}"),
        ],
    ) && let Some(found) = parse_lines(&output).first()
    {
        return Some(Copy {
            sha: found.sha.clone(),
            subject: found.subject.clone(),
            how: "recorded cherry-pick",
        });
    }

    // git cherry compares by patch id, so a copy with a different sha still matches.
    // A leading "-" means the deployed commit already contains an equivalent change.
    let marks = match repo.run(Verb::Cherry, &[deployed, commit]) {
        Ok(output) if output.ok => output,
        _ => {
            repo.note_missed_read();
            return None;
        }
    };
    let equivalent = marks.lines().into_iter().any(|line| {
        let mut parts = line.split_whitespace();
        parts.next() == Some("-") && parts.next().is_some_and(|sha| sha == commit)
    });
    if !equivalent {
        return None;
    }

    // Name the copy where possible: a cherry-pick keeps the original subject.
    let subject = repo.subject(commit).unwrap_or_default();
    if !subject.is_empty()
        && let Ok(output) = repo.run(
            Verb::Log,
            &[
                &format!("{commit}..{deployed}"),
                "--format=%h%x09%s",
                "--fixed-strings",
                &format!("--grep={subject}"),
            ],
        )
        // Exact, because a revert of the copy quotes the subject too.
        && let Some(found) = parse_lines(&output)
            .into_iter()
            .find(|line| line.subject == subject)
    {
        return Some(Copy {
            sha: found.sha,
            subject: found.subject,
            how: "identical change",
        });
    }

    Some(Copy {
        sha: String::new(),
        subject,
        how: "identical change",
    })
}

/// Every commit reverted before `deployed` and not put back by a revert of the
/// revert. One pass collects them all, because every revert names what it undid.
pub fn reverted_commits(repo: &Repo, deployed: &str) -> Vec<String> {
    let output = match repo.run(
        Verb::Log,
        &[
            deployed,
            "--format=%x1e%H%n%b",
            "--fixed-strings",
            "--grep=This reverts commit",
        ],
    ) {
        Ok(output) if output.ok => output,
        _ => {
            repo.note_missed_read();
            return Vec::new();
        }
    };

    // Each revert, paired with the commit it undid.
    let mut undone: Vec<(String, String)> = Vec::new();
    for record in output.stdout.split('\x1e') {
        let Some((revert, body)) = record.split_once('\n') else {
            continue;
        };
        for sha in body.lines().filter_map(reverted_sha) {
            undone.push((revert.trim().to_string(), sha));
        }
    }

    let mut found = Vec::new();
    for (revert, sha) in &undone {
        if is_in_effect(revert, &undone) && !found.contains(sha) {
            found.push(sha.clone());
        }
    }

    // A reverted merge undid every commit it brought in.
    let mut brought_in = Vec::new();
    for (merge, first_parent) in merges_among(repo, &found) {
        brought_in.extend(commits_brought_in(repo, &merge, &first_parent));
    }
    for sha in brought_in {
        if !found.contains(&sha) {
            found.push(sha);
        }
    }
    found
}

/// The sha a "This reverts commit <sha>." line names.
fn reverted_sha(line: &str) -> Option<String> {
    let (_, tail) = line.split_once("This reverts commit ")?;
    let sha: String = tail.chars().take_while(char::is_ascii_hexdigit).collect();
    (sha.len() >= 7).then_some(sha)
}

/// Whether a revert still holds, because no revert in effect undid it.
fn is_in_effect(revert: &str, undone: &[(String, String)]) -> bool {
    !undone
        .iter()
        .any(|(other, sha)| revert.starts_with(sha.as_str()) && is_in_effect(other, undone))
}

/// Whether a short sha names one of the reverted commits.
pub fn was_reverted(short_sha: &str, reverted: &[String]) -> bool {
    !short_sha.is_empty() && reverted.iter().any(|full| full.starts_with(short_sha))
}

#[cfg(test)]
mod tests {
    use super::{reverts_subject, strip_pr_suffix};

    #[test]
    fn only_the_revert_form_of_a_subject_reverts_it() {
        assert!(reverts_subject("Revert \"Update README\"", "Update README"));
        assert!(reverts_subject(
            "Revert \"feat: export (#412)\" (#450)",
            "feat: export"
        ));
        assert!(!reverts_subject(
            "Revert the logo and Update README",
            "Update README"
        ));
        assert!(!reverts_subject(
            "Revert \"Update README links\"",
            "Update README"
        ));
    }

    #[test]
    fn a_squash_merge_subject_loses_its_pull_request_number() {
        assert_eq!(
            strip_pr_suffix("feat(billing): add invoice export (#412)"),
            "feat(billing): add invoice export"
        );
    }

    #[test]
    fn a_subject_without_one_is_left_alone() {
        assert_eq!(strip_pr_suffix("plain subject"), "plain subject");
        assert_eq!(
            strip_pr_suffix("mentions (#notanumber)"),
            "mentions (#notanumber)"
        );
    }
}
