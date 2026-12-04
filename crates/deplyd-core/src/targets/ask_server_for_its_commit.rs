//! Asking a server which commit it runs, and comparing that with what GitHub says
//! was deployed there.

use std::collections::HashMap;

use crate::command_context::Context;
use crate::gateway::request_version_endpoint::Probe;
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
#[path = "ask_server_for_its_commit_tests.rs"]
mod tests;
