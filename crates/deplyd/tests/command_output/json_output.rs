//! `--json`: the same answers as the text report, and nothing else on stdout.

use super::*;

#[test]
fn json_and_text_agree_about_the_verdict() {
    let world = deployed(&[]);

    let (text, text_code) =
        world
            .sandbox
            .deplyd_stubbed(&["status", "pr", "101", "-A", "Ada Lovelace"]);
    let (json, json_code) =
        world
            .sandbox
            .deplyd_stubbed(&["status", "pr", "101", "-A", "Ada Lovelace", "--json"]);

    assert_eq!(
        text_code, json_code,
        "the exit code cannot depend on the format"
    );

    let parsed: serde_json::Value =
        serde_json::from_str(json.trim()).unwrap_or_else(|e| panic!("{e}\n{json}"));
    assert_eq!(parsed["change"]["status"], "deplyd");
    assert!(parsed["change"]["targets"][0]["reasons"][0].is_string());
    assert!(text.contains("DEPLYD"));
}

#[test]
fn json_output_is_the_only_thing_on_stdout() {
    // A script redirects stdout. Progress chatter belongs on stderr or it lands in
    // the middle of the document.
    let world = deployed(&[]);
    let (_, _) = world
        .sandbox
        .deplyd_stubbed(&["status", "-A", "Ada Lovelace"]);

    let stdout_only = world
        .sandbox
        .deplyd_stdout(&["status", "-A", "Ada Lovelace", "--json"]);
    serde_json::from_str::<serde_json::Value>(stdout_only.trim())
        .unwrap_or_else(|e| panic!("stdout was not one JSON document: {e}\n{stdout_only}"));
}

#[test]
fn the_status_json_lists_targets_and_changes() {
    let world = deployed(&[]);
    let stdout = world
        .sandbox
        .deplyd_stdout(&["status", "-A", "Ada Lovelace", "--json"]);
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).expect("json");

    assert_eq!(parsed["author"], "Ada Lovelace");
    assert_eq!(parsed["targets"][0]["label"], "API");
    assert_eq!(parsed["targets"][0]["state"], "deplyd");
    assert!(
        parsed["changes"]
            .as_array()
            .is_some_and(|changes| !changes.is_empty()),
        "changes should be listed: {parsed}"
    );
}

#[test]
fn the_json_uses_the_same_vocabulary_as_the_report() {
    let world = deployed(&[]);

    let deployd =
        world
            .sandbox
            .deplyd_stdout(&["status", "pr", "101", "-A", "Ada Lovelace", "--json"]);
    let parsed: serde_json::Value = serde_json::from_str(deployd.trim()).expect("json");

    assert_eq!(parsed["change"]["kind"], "pullRequest");
    assert_eq!(parsed["change"]["status"], "deplyd");
    assert_eq!(parsed["change"]["targets"][0]["status"], "deplyd");
    assert_eq!(parsed["targets"][0]["state"], "deplyd");

    let not_deployd =
        world
            .sandbox
            .deplyd_stdout(&["status", "pr", "102", "-A", "Ada Lovelace", "--json"]);
    let parsed: serde_json::Value = serde_json::from_str(not_deployd.trim()).expect("json");
    assert_eq!(parsed["change"]["status"], "not-deplyd");
    assert_eq!(parsed["change"]["targets"][0]["status"], "not-deplyd");

    // Nothing anywhere still says live.
    for document in [deployd, not_deployd] {
        assert!(
            !document.contains("\"live\"") && !document.contains("\"not-live\""),
            "the old vocabulary survives in:\n{document}"
        );
    }
}

#[test]
fn a_commit_is_not_given_fields_a_commit_does_not_have() {
    let world = deployed(&[]);
    let stdout = world.sandbox.deplyd_stdout(&[
        "status",
        "commit",
        &world.inside,
        "-A",
        "Ada Lovelace",
        "--json",
    ]);
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).expect("json");

    assert_eq!(parsed["change"]["kind"], "commit");
    assert_eq!(parsed["change"]["status"], "deplyd");
    // A commit has no pull request number, no merge state and no branch, so it is
    // given none rather than zero and empty string.
    for absent in ["number", "state", "branch", "commitSource"] {
        assert!(
            parsed["change"][absent].is_null(),
            "a commit should not carry {absent}: {parsed}"
        );
    }
}
