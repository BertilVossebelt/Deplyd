//! `config init`, `remember`, `completions`, and an unreadable settings file.

use crate::support::{API_WORKFLOW, Sandbox};

#[test]
fn an_unreadable_settings_file_stops_rather_than_being_ignored() {
    let sandbox = Sandbox::empty();
    sandbox.workflow("deploy-production.yml", API_WORKFLOW);
    sandbox.write("services/api/a.txt", "a");
    sandbox.commit("first");
    sandbox.write(".deplyd.json", "{ this is not json");
    sandbox.commit("add a broken settings file");

    let (output, code) = sandbox.deplyd_stubbed(&["config"]);
    assert!(output.contains("could not be read"), "got:\n{output}");
    assert!(output.contains(".deplyd.json"), "and names the file");
    assert_eq!(code, 2);
}

#[test]
fn init_writes_what_detection_found_and_leaves_the_repo_alone() {
    let sandbox = Sandbox::empty();
    sandbox.workflow("deploy-production.yml", API_WORKFLOW);
    sandbox.write("services/api/a.txt", "a");
    sandbox.commit("first");

    let (output, code) = sandbox.deplyd_stubbed(&["config", "init"]);
    assert!(output.contains("Wrote "), "got:\n{output}");
    assert!(
        output.contains("your repository is left alone"),
        "got:\n{output}"
    );
    assert_eq!(code, 0);

    // An empty syncBranches is written too, so the key can be found and filled in.
    let written = output
        .lines()
        .find_map(|line| line.trim().strip_prefix("Wrote "))
        .expect("the path it wrote");
    let text = std::fs::read_to_string(written.trim()).expect("the written file");
    assert!(
        text.contains("\"syncBranches\": []"),
        "got:
{text}"
    );

    // Nothing landed in the working tree.
    assert!(
        !sandbox.repo().join(".deplyd.json").exists(),
        "init must not write into the repository"
    );

    // And running it again refuses rather than overwriting.
    let (again, again_code) = sandbox.deplyd_stubbed(&["config", "init"]);
    assert!(again.contains("already a settings file"), "got:\n{again}");
    assert_eq!(again_code, 2);

    // --force rewrites it.
    let (forced, forced_code) = sandbox.deplyd_stubbed(&["config", "init", "--force"]);
    assert!(forced.contains("Wrote "), "got:\n{forced}");
    assert_eq!(forced_code, 0);
}

#[test]
fn remember_keeps_a_default_and_says_where() {
    let sandbox = Sandbox::empty();
    sandbox.workflow("deploy-production.yml", API_WORKFLOW);
    sandbox.commit("first");

    let (output, code) = sandbox.deplyd_stubbed(&["remember", "author", "Ada Lovelace"]);
    assert!(output.contains("Saved to"), "got:\n{output}");
    assert!(output.contains("author = Ada Lovelace"), "got:\n{output}");
    assert_eq!(code, 0);

    let (reset, reset_code) = sandbox.deplyd_stubbed(&["remember", "author", "reset"]);
    assert!(reset.contains("Saved to"), "got:\n{reset}");
    assert!(!reset.contains("author ="), "got:\n{reset}");
    assert_eq!(reset_code, 0);

    let (bad, bad_code) = sandbox.deplyd_stubbed(&["remember", "nonsense", "x"]);
    assert!(bad.contains("What should be remembered?"), "got:\n{bad}");
    assert_eq!(bad_code, 2);
}

#[test]
fn completions_are_generated_for_every_shell_clap_knows() {
    let sandbox = Sandbox::empty();
    for shell in ["bash", "zsh", "fish", "powershell", "elvish"] {
        let script = sandbox.deplyd_stdout(&["completions", shell]);
        assert!(
            script.len() > 200 && script.contains("deplyd"),
            "{shell} produced nothing usable"
        );
    }
}
