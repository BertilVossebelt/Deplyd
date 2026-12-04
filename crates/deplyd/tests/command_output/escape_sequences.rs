//! Text from GitHub or the repository cannot steer the terminal.

use crate::support::merged_pr_json;

use super::*;

#[test]
fn a_title_cannot_send_the_terminal_escape_sequences() {
    let world = deployed(&[]);
    world.sandbox.stub(
        "pr-101.json",
        &merged_pr_json(101, r"the first \u001b]0;owned\u0007thing", &world.inside),
    );
    let (output, _) = world
        .sandbox
        .deplyd_stubbed(&["status", "pr", "101", "-A", "Ada Lovelace"]);

    assert!(output.contains("the first ]0;ownedthing"), "got:\n{output}");
    assert!(
        !output.contains('\u{1b}') && !output.contains('\u{7}'),
        "got:\n{output:?}"
    );
}

#[test]
fn names_from_the_repository_cannot_send_escape_sequences_either() {
    let world = deployed(&[]);
    world.sandbox.write(
        ".deplyd.json",
        r#"{ "scopes": { "API\u001b]0;owned\u0007": ["services/api\u202e"] } }"#,
    );
    world.sandbox.commit("add settings");

    let (output, _) = world.sandbox.deplyd_stubbed(&["config"]);
    assert!(output.contains("API]0;owned"), "got:\n{output}");
    assert!(
        !output.contains('\u{1b}') && !output.contains('\u{7}') && !output.contains('\u{202e}'),
        "got:\n{output:?}"
    );
}
