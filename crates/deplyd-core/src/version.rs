//! Asking a server which commit it runs, and comparing that with what GitHub says
//! was deployed there.

use std::collections::HashMap;

use crate::context::Context;
use crate::gateway::version::Probe;
use crate::targets::{ServerCommit, TargetSet};

/// Fills in what the server says, for each target that has a version endpoint.
pub fn ask_servers(context: &Context, probe: &dyn Probe, targets: &mut TargetSet) {
    // Two targets can share one endpoint, so each address is asked once.
    let mut answers: HashMap<String, Result<String, String>> = HashMap::new();

    for target in &mut targets.targets {
        let Some(check) = context.version_check_for(&target.label) else {
            continue;
        };
        let answer = answers
            .entry(check.url.clone())
            .or_insert_with(|| probe.get(&check.url));
        target.server = Some(compare(&target.sha, answer, check.field.as_deref()));
    }
}

fn compare(deployed: &str, answer: &Result<String, String>, field: Option<&str>) -> ServerCommit {
    let body = match answer {
        Ok(body) => body,
        Err(why) => return ServerCommit::Unreadable(why.clone()),
    };
    let Some(commit) = read_commit(body, field) else {
        let message = "the answer names no commit";
        return ServerCommit::Unreadable(message.to_string());
    };

    // Servers often report a short sha.
    if deployed.starts_with(&commit) {
        ServerCommit::Matches(commit)
    } else {
        ServerCommit::Differs(commit)
    }
}

/// Finds the commit in a version answer, or in the value at a dotted path into its
/// JSON. The commit may sit inside other text, like `0.2.829+b23de9a`.
pub fn read_commit(body: &str, field: Option<&str>) -> Option<String> {
    let parsed: serde_json::Value;
    let text = match field {
        None => body,
        Some(path) => {
            parsed = serde_json::from_str(body).ok()?;
            let mut value = &parsed;
            for key in path.split('.') {
                value = value.get(key)?;
            }
            value.as_str()?
        }
    };

    let mut candidates: Vec<&str> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| (7..=40).contains(&word.len()))
        .filter(|word| word.chars().all(|c| c.is_ascii_hexdigit()))
        .collect();

    // Next to a word with letters, a word of only digits is a date or build number.
    let has_letters = |word: &&str| word.chars().any(|c| c.is_ascii_alphabetic());
    if candidates.iter().any(has_letters) {
        candidates.retain(has_letters);
    }

    // Two of them could be any two things, so neither is trusted.
    match candidates.as_slice() {
        [commit] => Some(commit.to_ascii_lowercase()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEPLOYED: &str = "0a2f0fd1b2c3d4e5f60718293a4b5c6d7e8f9012";

    #[test]
    fn a_plain_answer_is_the_commit() {
        assert_eq!(read_commit(" 0A2F0FD\n", None), Some("0a2f0fd".into()));
    }

    #[test]
    fn a_field_is_read_from_json() {
        let body = r#"{"build":{"commit":"0a2f0fd1"}}"#;
        assert_eq!(
            read_commit(body, Some("build.commit")),
            Some("0a2f0fd1".into())
        );
        assert_eq!(read_commit(body, Some("build.sha")), None);
    }

    #[test]
    fn a_commit_inside_a_version_is_found() {
        assert_eq!(
            read_commit("0.2.829+b23de9a393", None),
            Some("b23de9a393".into())
        );
        assert_eq!(
            read_commit(r#""0.2.829+b23de9a393""#, None),
            Some("b23de9a393".into())
        );
    }

    #[test]
    fn a_number_of_digits_only_gives_way_to_a_commit_with_letters() {
        assert_eq!(read_commit("1234567", None), Some("1234567".into()));
        assert_eq!(
            read_commit("v1 20261128 0a2f0fd", None),
            Some("0a2f0fd".into())
        );
    }

    #[test]
    fn two_possible_commits_are_refused() {
        assert_eq!(read_commit("0a2f0fd cb3717c", None), None);
    }

    #[test]
    fn text_that_is_not_a_commit_is_refused() {
        assert_eq!(read_commit("ok", None), None);
        assert_eq!(read_commit("abc", None), None);
        assert_eq!(read_commit("<html></html>", None), None);
    }

    #[test]
    fn a_short_sha_matches_the_start_of_the_deployed_one() {
        let answer = Ok("0a2f0fd".to_string());
        assert_eq!(
            compare(DEPLOYED, &answer, None),
            ServerCommit::Matches("0a2f0fd".into())
        );
    }

    #[test]
    fn another_commit_differs() {
        let answer = Ok("cb3717c".to_string());
        assert_eq!(
            compare(DEPLOYED, &answer, None),
            ServerCommit::Differs("cb3717c".into())
        );
    }

    #[test]
    fn a_failed_request_is_unreadable() {
        let answer = Err("the server answered 503".to_string());
        assert_eq!(
            compare(DEPLOYED, &answer, None),
            ServerCommit::Unreadable("the server answered 503".into())
        );
    }
}
