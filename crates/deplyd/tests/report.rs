//! The report, end to end: a real repository, a GitHub made of files, and the
//! binary driven the way a person drives it.
//!
//! These cover what only running the whole thing can: the wording, the exit codes,
//! and whether the JSON a script reads says the same as the text a person reads.

mod support;

use support::{API_WORKFLOW, Sandbox, jobs_json, merged_pr_json, runs_json};

/// A repository with one deploy, one merged change inside it, and one after it.
struct Deployed {
    sandbox: Sandbox,
    inside: String,
    after: String,
    deployed_sha: String,
}

fn deployed(skipped: &[&str]) -> Deployed {
    let sandbox = Sandbox::empty();
    sandbox.workflow("deploy-production.yml", API_WORKFLOW);
    sandbox.write("services/api/one.txt", "one");
    let inside = sandbox.commit("feat: the first thing (#101)");
    let deployed_sha = sandbox.commit("Merge pull request #101");

    sandbox.write("services/api/two.txt", "two");
    let after = sandbox.commit("feat: the second thing (#102)");

    sandbox.set_origin("acme/widgets");
    sandbox.stub(
        "runs-deploy-production.yml.json",
        &runs_json(500, &deployed_sha),
    );
    sandbox.stub("jobs-500.json", &jobs_json(9000, "deploy-api", skipped));
    sandbox.stub(
        "pr-101.json",
        &merged_pr_json(101, "the first thing", &inside),
    );
    sandbox.stub(
        "pr-102.json",
        &merged_pr_json(102, "the second thing", &after),
    );

    Deployed {
        sandbox,
        inside,
        after,
        deployed_sha,
    }
}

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

#[test]
fn a_change_inside_the_deploy_reads_as_deployd_and_exits_one() {
    let world = deployed(&[]);
    let (output, code) =
        world
            .sandbox
            .deplyd_stubbed(&["status", "pr", "101", "-A", "Ada Lovelace"]);

    assert!(output.contains("DEPLYD"), "got:\n{output}");
    assert!(!output.contains("NOT DEPLYD"), "got:\n{output}");
    assert_eq!(code, 1);
}

/// The same deploy, with a version endpoint set for its target.
fn with_version(world: &Deployed) {
    let settings = r#"{ "verify": [{ "target": "API", "url": "https://api.example.com/version", "field": "commit" }] }"#;
    world.sandbox.write(".deplyd.json", settings);
}

const VERSION_STUB: &str = "version-api-example-com-version.txt";

#[test]
fn a_server_running_the_deployed_commit_reads_as_verified_and_exits_zero() {
    let world = deployed(&[]);
    with_version(&world);
    let short: String = world.deployed_sha.chars().take(7).collect();
    world
        .sandbox
        .stub(VERSION_STUB, &format!(r#"{{ "commit": "{short}" }}"#));

    let (output, code) =
        world
            .sandbox
            .deplyd_stubbed(&["status", "pr", "101", "-A", "Ada Lovelace"]);
    let json =
        world
            .sandbox
            .deplyd_stdout(&["status", "pr", "101", "-A", "Ada Lovelace", "--json"]);

    assert!(output.contains("VERIFIED"), "got:\n{output}");
    assert_eq!(code, 0);
    let parsed: serde_json::Value =
        serde_json::from_str(json.trim()).unwrap_or_else(|e| panic!("{e}\n{json}"));
    assert_eq!(parsed["change"]["status"], "verified");
    assert_eq!(parsed["targets"][0]["server"]["verified"], true);
}

#[test]
fn a_server_running_another_commit_reads_as_uncertain() {
    let world = deployed(&[]);
    with_version(&world);
    world
        .sandbox
        .stub(VERSION_STUB, r#"{ "commit": "abc1234" }"#);

    let (output, code) =
        world
            .sandbox
            .deplyd_stubbed(&["status", "pr", "101", "-A", "Ada Lovelace"]);

    assert!(output.contains("UNCERTAIN"), "got:\n{output}");
    assert!(output.contains("the server runs abc1234"), "got:\n{output}");
    assert_eq!(code, 7);
}

#[test]
fn a_server_that_cannot_be_asked_leaves_the_verdict_alone() {
    let world = deployed(&[]);
    with_version(&world);

    let (output, code) =
        world
            .sandbox
            .deplyd_stubbed(&["status", "pr", "101", "-A", "Ada Lovelace"]);

    assert!(output.contains("could not ask"), "got:\n{output}");
    assert!(!output.contains("VERIFIED"), "got:\n{output}");
    assert_eq!(code, 1);
}

#[test]
fn a_change_after_the_deploy_reads_as_not_deployd_and_exits_three() {
    let world = deployed(&[]);
    let (output, code) =
        world
            .sandbox
            .deplyd_stubbed(&["status", "pr", "102", "-A", "Ada Lovelace"]);

    assert!(output.contains("NOT DEPLYD"), "got:\n{output}");
    assert_eq!(code, 3);
}

#[test]
fn a_rollback_by_re_running_an_older_deploy_is_what_is_live() {
    let world = deployed(&[]);
    // Run 500 was made first but re-run last, so it deployed after run 510.
    world.sandbox.stub(
        "runs-deploy-production.yml.json",
        &format!(
            "{{\"workflow_runs\":[              {{\"id\":510,\"created_at\":\"2026-09-24T11:00:00Z\",\"run_started_at\":\"2026-09-24T11:00:00Z\",                \"html_url\":\"https://github.invalid/x/510\",\"status\":\"completed\",                \"conclusion\":\"success\",\"head_sha\":\"{after}\"}},              {{\"id\":500,\"created_at\":\"2026-09-24T10:00:00Z\",\"run_started_at\":\"2026-09-24T12:00:00Z\",                \"run_attempt\":2,\"html_url\":\"https://github.invalid/x/500\",\"status\":\"completed\",                \"conclusion\":\"success\",\"head_sha\":\"{deployed}\"}}]}}",
            after = world.after,
            deployed = world.deployed_sha
        ),
    );
    world
        .sandbox
        .stub("jobs-510.json", &jobs_json(9010, "deploy-api", &[]));

    let (output, code) =
        world
            .sandbox
            .deplyd_stubbed(&["status", "pr", "102", "-A", "Ada Lovelace"]);

    assert!(
        output.contains("NOT DEPLYD"),
        "got:
{output}"
    );
    assert_eq!(code, 3);
}

#[test]
fn the_same_question_about_a_commit_gives_the_same_answer() {
    let world = deployed(&[]);

    let (inside, inside_code) =
        world
            .sandbox
            .deplyd_stubbed(&["status", "commit", &world.inside, "-A", "Ada Lovelace"]);
    assert!(inside.contains("DEPLYD"), "got:\n{inside}");
    assert!(
        inside.contains(&format!("commit {}", &world.inside[..7])),
        "a commit is labelled as a commit:\n{inside}"
    );
    assert!(!inside.contains("PR #"), "and never as a pull request");
    assert_eq!(inside_code, 1);

    let (after, after_code) =
        world
            .sandbox
            .deplyd_stubbed(&["status", "commit", &world.after, "-A", "Ada Lovelace"]);
    assert!(after.contains("NOT DEPLYD"), "got:\n{after}");
    assert_eq!(after_code, 3);
}

#[test]
fn skipped_steps_are_listed_one_per_line() {
    let world = deployed(&["Build the front-end bundle", "Warm the cache"]);
    let (output, _) = world
        .sandbox
        .deplyd_stubbed(&["status", "pr", "101", "-A", "Ada Lovelace"]);

    let steps = ["Build the front-end bundle", "Warm the cache"];
    let mut seen: Vec<&str> = Vec::new();
    for step in steps {
        let line = output
            .lines()
            .find(|line| line.contains(step))
            .unwrap_or_else(|| panic!("{step} missing from:\n{output}"));
        // Alone on its line: only the field label may come before it.
        assert!(
            line.trim_end().ends_with(step),
            "a skipped step should end its line, got {line:?}"
        );
        seen.push(line);
    }
    assert!(seen[0] != seen[1], "both steps landed on the same line");
    assert!(
        seen[0].contains("skipped"),
        "the first line should carry the label, got {:?}",
        seen[0]
    );
}

#[test]
fn the_status_report_dates_and_labels_every_change() {
    let world = deployed(&[]);
    let (output, code) = world
        .sandbox
        .deplyd_stubbed(&["status", "-A", "Ada Lovelace"]);

    assert!(
        output.contains("deplyd changes") && output.contains("Ada Lovelace"),
        "got:\n{output}"
    );
    assert!(output.contains("PR #101"), "got:\n{output}");
    // A date column, as YYYY-MM-DD HH:MM.
    assert!(
        output
            .lines()
            .any(|line| { line.contains("PR #101") && line.contains("2026-") }),
        "every row should carry a date:\n{output}"
    );
    assert_eq!(code, 0, "status answers whenever it can answer at all");
}

#[test]
fn the_status_report_lists_changes_from_both_sides_of_a_merge() {
    let sandbox = Sandbox::empty();
    sandbox.workflow("deploy-production.yml", API_WORKFLOW);
    sandbox.write("services/api/one.txt", "one");
    sandbox.commit("feat: the base (#100)");

    // The same change lands on both branches, so the merge leaves the scope as the
    // first parent had it and a path filter would skip the second parent.
    sandbox.git(&["switch", "-q", "-c", "side"]);
    sandbox.write("services/api/two.txt", "two");
    sandbox.commit("feat: the change on side (#300)");
    sandbox.git(&["switch", "-q", "main"]);
    sandbox.write("services/api/two.txt", "two");
    sandbox.commit("feat: the change on main (#301)");
    sandbox.git(&["merge", "-q", "--no-ff", "-m", "Merge side", "side"]);
    let deployed_sha = sandbox.commit("chore: after the merge");

    sandbox.set_origin("acme/widgets");
    sandbox.stub(
        "runs-deploy-production.yml.json",
        &runs_json(500, &deployed_sha),
    );
    sandbox.stub("jobs-500.json", &jobs_json(9000, "deploy-api", &[]));

    let (output, _) = sandbox.deplyd_stubbed(&["status", "-A", "Ada Lovelace"]);

    assert!(output.contains("PR #301"), "got:\n{output}");
    assert!(output.contains("PR #300"), "got:\n{output}");
}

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
    assert_eq!(parsed["change"]["uncertain"], false);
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

/// The same repository with a second deploy, run 501, that ships the change after.
fn deployed_twice() -> Deployed {
    let world = deployed(&[]);
    let first = runs_json(500, &world.deployed_sha);
    let second = runs_json(501, &world.after).replace("2026-09-24", "2026-09-25");
    let unwrap = |runs: &str| {
        runs.trim_start_matches("{\"workflow_runs\":[")
            .trim_end_matches("]}")
            .to_string()
    };
    let both = format!(
        "{{\"workflow_runs\":[{},{}]}}",
        unwrap(&second),
        unwrap(&first)
    );
    world.sandbox.stub("runs-deploy-production.yml.json", &both);
    world
        .sandbox
        .stub("jobs-501.json", &jobs_json(9001, "deploy-api", &[]));
    world
}

#[test]
fn a_run_lists_what_it_brought_since_the_deploy_before_it() {
    let world = deployed_twice();
    let (output, code) = world.sandbox.deplyd_stubbed(&["status", "run", "501"]);

    let brought: Vec<&str> = output
        .lines()
        .skip_while(|line| !line.contains("brought"))
        .take_while(|line| !line.trim().is_empty())
        .collect();
    assert!(
        brought.iter().any(|line| line.contains("PR #102")),
        "got:\n{output}"
    );
    assert!(
        !brought.iter().any(|line| line.contains("PR #101")),
        "the change from the deploy before should not be listed:\n{output}"
    );
    assert_eq!(code, 0);
}

#[test]
fn a_run_whose_previous_deploy_is_unknown_says_so() {
    let world = deployed_twice();
    let (output, _) = world.sandbox.deplyd_stubbed(&["status", "run", "500"]);

    assert!(
        output.contains("not among the recent runs"),
        "got:\n{output}"
    );
}

#[test]
fn a_run_that_is_not_among_the_recent_ones_is_refused_clearly() {
    let world = deployed_twice();
    let (output, code) = world.sandbox.deplyd_stubbed(&["status", "run", "999"]);

    assert!(output.contains("Run 999 is not among"), "got:\n{output}");
    assert_ne!(code, 0);
}

#[test]
fn a_change_a_later_deploy_rolled_back_says_it_was_live() {
    let world = deployed_twice();
    let unwrap = |runs: &str| {
        runs.trim_start_matches("{\"workflow_runs\":[")
            .trim_end_matches("]}")
            .to_string()
    };
    let runs = [
        runs_json(502, &world.deployed_sha).replace("2026-09-24", "2026-09-26"),
        runs_json(501, &world.after).replace("2026-09-24", "2026-09-25"),
        runs_json(500, &world.deployed_sha),
    ];
    let all: Vec<String> = runs.iter().map(|run| unwrap(run)).collect();
    let listing = format!("{{\"workflow_runs\":[{}]}}", all.join(","));
    world
        .sandbox
        .stub("runs-deploy-production.yml.json", &listing);
    world
        .sandbox
        .stub("jobs-502.json", &jobs_json(9002, "deploy-api", &[]));

    let (output, code) = world
        .sandbox
        .deplyd_stubbed(&["status", "commit", &world.after]);

    assert!(
        output.contains("NOT DEPLYD"),
        "got:
{output}"
    );
    assert!(
        output.contains("was live"),
        "got:
{output}"
    );
    assert!(
        output.contains("by run 501"),
        "got:
{output}"
    );
    assert_eq!(code, 3);
}

#[test]
fn a_change_never_deployed_does_not_say_it_was_live() {
    let world = deployed(&[]);
    let (output, code) = world
        .sandbox
        .deplyd_stubbed(&["status", "commit", &world.after]);

    assert!(
        output.contains("NOT DEPLYD"),
        "got:
{output}"
    );
    assert!(
        !output.contains("was live"),
        "got:
{output}"
    );
    assert_eq!(code, 3);
}

#[test]
fn recent_runs_are_listed_newest_first() {
    let world = deployed_twice();
    let (output, code) = world.sandbox.deplyd_stubbed(&["list", "runs"]);

    let newer = output.find("501").expect(&output);
    let older = output.find("500").expect(&output);
    assert!(newer < older, "got:\n{output}");
    assert!(output.contains("status run <id>"), "got:\n{output}");
    assert_eq!(code, 0);
}

#[test]
fn paging_past_the_end_says_so_rather_than_counting_backwards() {
    let world = deployed(&[]);
    let (output, _) =
        world
            .sandbox
            .deplyd_stubbed(&["status", "-A", "Ada Lovelace", "--skip", "500"]);

    assert!(
        output.contains("nothing left after skipping 500"),
        "got:\n{output}"
    );
}

#[test]
fn a_pull_request_that_does_not_exist_exits_six() {
    let world = deployed(&[]);
    let (output, code) =
        world
            .sandbox
            .deplyd_stubbed(&["status", "pr", "999", "-A", "Ada Lovelace"]);

    assert!(output.contains("not found"), "got:\n{output}");
    assert_eq!(code, 6);
}

#[test]
fn a_commit_this_clone_does_not_have_is_refused_clearly() {
    let world = deployed(&[]);
    let (output, code) = world.sandbox.deplyd_stubbed(&[
        "status",
        "commit",
        "0000000000000000000000000000000000000000",
        "-A",
        "Ada",
    ]);

    assert!(output.contains("No such commit"), "got:\n{output}");
    assert_eq!(code, 2, "deplyd could not answer, which is not a verdict");
}

#[test]
fn a_change_outside_every_scope_shows_what_was_compared() {
    let sandbox = Sandbox::empty();
    sandbox.workflow("deploy-production.yml", API_WORKFLOW);
    sandbox.write("services/api/a.txt", "a");
    sandbox.commit("first");
    sandbox.write("docs/readme.md", "words");
    let elsewhere = sandbox.commit("docs: tidy (#300)");
    let deployed_sha = sandbox.commit("Merge pull request #300");

    sandbox.set_origin("acme/widgets");
    sandbox.stub(
        "runs-deploy-production.yml.json",
        &runs_json(600, &deployed_sha),
    );
    sandbox.stub("jobs-600.json", &jobs_json(9100, "deploy-api", &[]));
    sandbox.stub(
        "pr-300.json",
        &merged_pr_json(300, "docs: tidy", &elsewhere),
    );

    let (output, code) = sandbox.deplyd_stubbed(&["status", "pr", "300", "-A", "Ada Lovelace"]);

    assert!(output.contains("NOT COVERED"), "got:\n{output}");
    assert!(
        output.contains("covers services/api"),
        "it names what each target covers"
    );
    assert!(
        output.contains("docs/readme.md"),
        "and the files it compared"
    );
    assert!(output.contains("\"scopes\""), "and how to fix it");
    assert_eq!(code, 3);
}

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
fn runs_that_never_succeeded_are_not_reported_as_unrecognised_jobs() {
    // "No deploy jobs recognised" sends people to look at job names. When nothing
    // succeeded, the job names were never the problem.
    let sandbox = Sandbox::empty();
    sandbox.workflow("deploy-production.yml", API_WORKFLOW);
    sandbox.write("services/api/a.txt", "a");
    let head = sandbox.commit("first");
    sandbox.set_origin("acme/widgets");

    sandbox.stub(
        "runs-deploy-production.yml.json",
        &format!(
            "{{\"workflow_runs\":[{{\"id\":700,\"created_at\":\"2026-09-24T10:00:00Z\",\
              \"html_url\":\"https://github.invalid/x\",\"status\":\"completed\",\
              \"conclusion\":\"failure\",\"head_sha\":\"{head}\"}}]}}"
        ),
    );

    let (output, code) = sandbox.deplyd_stubbed(&["status", "-A", "Ada Lovelace"]);
    assert!(
        output.contains("No successful") && output.contains("none of them succeeded"),
        "got:\n{output}"
    );
    assert!(
        !output.contains("recognised"),
        "it should not send them looking at job names:\n{output}"
    );
    assert_eq!(code, 2);
}

#[test]
fn a_workflow_that_never_ran_says_that_instead() {
    let sandbox = Sandbox::empty();
    sandbox.workflow("deploy-production.yml", API_WORKFLOW);
    sandbox.write("services/api/a.txt", "a");
    sandbox.commit("first");
    sandbox.set_origin("acme/widgets");
    sandbox.stub("runs-deploy-production.yml.json", "{\"workflow_runs\":[]}");

    let (output, code) = sandbox.deplyd_stubbed(&["status", "-A", "Ada Lovelace"]);
    assert!(
        output.contains("No production deploy runs found"),
        "got:\n{output}"
    );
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

#[test]
fn a_spent_allowance_is_said_rather_than_reported_as_nothing() {
    // A refused request answers empty, so without this deplyd would report no
    // targets and nothing live - neither of which is a fact about the repo.
    let world = deployed(&[]);
    world.sandbox.stub("rate-limited", "1800");

    let (output, code) = world
        .sandbox
        .deplyd_stubbed(&["status", "-A", "Ada Lovelace"]);

    assert!(
        output.contains("allowance is spent"),
        "it should name the reason, got:
{output}"
    );
    assert!(
        output.contains("30m"),
        "and say how long until it refills, got:
{output}"
    );
    assert!(
        !output.contains("No deploy workflows") && !output.contains("no targets"),
        "and must not pass the empty answer off as a finding, got:
{output}"
    );
    assert_eq!(code, 2, "deplyd could not answer, which is not a verdict");
}

#[test]
fn a_watcher_waits_out_a_spent_allowance_rather_than_dying_on_it() {
    // A one-off command stops and says so; a watcher waits it out, since exiting
    // would leave one started at boot dead until the machine restarts.
    let world = deployed(&[]);
    world.sandbox.stub("rate-limited", "600");

    let (output, code) = world
        .sandbox
        .deplyd_stubbed(&["watch", "--for", "30s", "--every", "10s", "--anyone"]);

    assert!(
        !output.contains("allowance is spent"),
        "that is the one-off wording; a watcher should not use it:
{output}"
    );
    assert!(
        output.contains("time is up"),
        "it should end on its own deadline rather than on the refusal:
{output}"
    );
    assert_eq!(
        code, 0,
        "a deadline is not a failure:
{output}"
    );
}
