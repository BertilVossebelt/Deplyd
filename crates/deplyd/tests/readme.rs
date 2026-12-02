//! The claims of the README and the docs, checked against the binary.
//!
//! Documentation drifts silently. These are the claims that would mislead someone
//! following the docs, so they are asserted rather than trusted.

mod support;

use std::path::Path;

use support::Sandbox;

fn workspace_file(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .join(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("{} should be readable", path.display()))
}

fn readme_and_docs() -> String {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    let mut text = workspace_file("README.md");
    for entry in std::fs::read_dir(docs).expect("docs should be readable") {
        let path = entry.expect("docs entry").path();
        if path.extension().is_some_and(|extension| extension == "md") {
            text.push_str(&std::fs::read_to_string(path).expect("doc should be readable"));
        }
    }
    text
}

/// The verbs the binary offers, in the order `--help` prints them. Asked of the
/// binary, so this is what a README reader could actually run.
fn verbs_the_binary_offers() -> Vec<String> {
    let sandbox = Sandbox::empty();
    let help = sandbox.deplyd_stdout(&["--help"]);
    let listed: Vec<String> = help
        .lines()
        .skip_while(|line| !line.starts_with("Commands:"))
        .skip(1)
        .take_while(|line| line.starts_with("  "))
        .filter_map(|line| line.split_whitespace().next().map(str::to_string))
        .collect();
    assert!(
        !listed.is_empty(),
        "could not read the command list:\n{help}"
    );
    listed
}

/// Every command the README puts forward, from both places it lists them. Prose
/// is deliberately not read: a sentence mentioning a verb is not a promise the
/// way a listing is.
fn commands_the_readme_lists(text: &str) -> Vec<(String, Option<String>)> {
    let mut found = Vec::new();

    // The listing is split into a code block per group of commands, and every
    // line of it spells out `deplyd`.
    let mut in_block = false;
    let mut block = Vec::new();
    for line in text.lines() {
        if line.starts_with("```") {
            in_block = !in_block;
            continue;
        }
        if in_block && line.starts_with("deplyd ") {
            block.push(line);
        }
    }
    for line in block {
        // The block is two columns, held apart by a run of spaces: the command
        // on the left, what it does on the right. Only the left half is a claim.
        let Some(command) = line.split("  ").find(|chunk| !chunk.trim().is_empty()) else {
            continue;
        };
        let words: Vec<&str> = command
            .trim()
            .trim_start_matches("deplyd")
            .split_whitespace()
            .collect();
        match words.as_slice() {
            // A third word is the argument, e.g. the 412 in `status pr 412`.
            [verb, second, ..] if second.starts_with('<') => found.push((verb.to_string(), None)),
            [verb, second, ..] => found.push((verb.to_string(), Some(second.to_string()))),
            [verb] => found.push((verb.to_string(), None)),
            [] => {}
        }
    }

    for line in text.lines() {
        let Some(rest) = line.trim_start().strip_prefix("| `deplyd ") else {
            continue;
        };
        if let Some(verb) = rest.split(['`', ' ']).next().filter(|v| !v.is_empty()) {
            found.push((verb.to_string(), None));
        }
    }

    found
}

#[test]
fn every_command_the_readme_lists_exists() {
    let text = workspace_file("docs/commands.md");
    let listed = verbs_the_binary_offers();
    let claimed = commands_the_readme_lists(&text);

    let sandbox = Sandbox::empty();
    for (verb, second) in &claimed {
        assert!(
            listed.contains(verb),
            "the README lists `deplyd {verb}`, which the binary does not offer.
             it offers: {listed:?}"
        );

        // A second word is a subcommand, and only the binary knows whether it
        // is one. A verb with no subcommands takes values instead, and then
        // the word has to be one its help names: `remember author` is fine
        // because `remember --help` says author.
        let Some(second) = second else { continue };
        let help = sandbox.deplyd_stdout(&[verb, "--help"]);
        let children: Vec<&str> = help
            .lines()
            .skip_while(|line| !line.starts_with("Commands:"))
            .skip(1)
            .take_while(|line| line.starts_with("  "))
            .filter_map(|line| line.split_whitespace().next())
            .collect();
        if children.is_empty() {
            let named = help
                .split(|c: char| !c.is_alphanumeric())
                .any(|word| word == second);
            assert!(
                named,
                "the README lists `deplyd {verb} {second}`, and {verb}'s help never mentions {second}:
{help}"
            );
            continue;
        }
        assert!(
            children.contains(&second.as_str()),
            "the README lists `deplyd {verb} {second}`, which {verb} does not take.
             it takes: {children:?}"
        );
    }

    assert!(
        claimed.len() >= 12,
        "expected to check both listings, saw {}",
        claimed.len()
    );
}

#[test]
fn every_command_the_binary_offers_is_in_the_readme() {
    // The other direction: a verb added without a line about it is a verb nobody
    // will find.
    let text = workspace_file("docs/commands.md");
    let listed = verbs_the_binary_offers();
    let claimed = commands_the_readme_lists(&text);

    for verb in &listed {
        assert!(
            claimed.iter().any(|(named, _)| named == verb),
            "the binary offers `deplyd {verb}`, which the README does not list"
        );
    }
}

#[test]
fn the_readme_does_not_still_use_the_old_vocabulary() {
    let text = readme_and_docs();
    // The old flags with the space before them, so PowerShell's ConvertFrom-Json passes.
    for stale in ["PUBLISHED", "NOT LIVE", "LIVE in", " -Json", " -RepoPath"] {
        assert!(
            !text.contains(stale),
            "the README still says {stale:?}, which the tool no longer prints"
        );
    }
}

#[test]
fn the_documented_exit_codes_are_the_ones_used() {
    use deplyd_core::verdict::{Status, exit_code};

    // The table in docs/scripting.md.
    assert_eq!(exit_code(Status::Verified, false), 0);
    assert_eq!(exit_code(Status::Deplyd, false), 1);
    assert_eq!(exit_code(Status::NotDeplyd, false), 3);
    assert_eq!(exit_code(Status::NotCovered, false), 3);
    assert_eq!(exit_code(Status::Reverted, false), 4);
    assert_eq!(exit_code(Status::NotMerged, false), 5);
    assert_eq!(exit_code(Status::NotFound, false), 6);
    assert_eq!(exit_code(Status::Deplyd, true), 7);

    let text = workspace_file("docs/scripting.md");
    for code in ['0', '2', '3', '4', '5', '6', '7', '1'] {
        assert!(
            text.contains(&format!("| `{code}`")),
            "exit code {code} is not in the README table"
        );
    }
}

#[test]
fn the_check_output_in_the_readme_matches_what_it_prints() {
    let text = workspace_file("docs/read-only.md");
    for name in deplyd_core::gateway::selfcheck::run() {
        assert!(
            text.contains(name.name),
            "deplyd check prints a row called {:?} that the README does not show",
            name.name
        );
    }
}
