//! `status pr` and `status commit`: the verdict, its exit code and what it says.

use crate::support::{API_WORKFLOW, Sandbox, jobs_json, merged_pr_json, runs_json};

use super::*;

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
    assert_eq!(code, 8);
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
fn a_pull_request_that_does_not_exist_exits_ten() {
    let world = deployed(&[]);
    let (output, code) =
        world
            .sandbox
            .deplyd_stubbed(&["status", "pr", "999", "-A", "Ada Lovelace"]);

    assert!(output.contains("not found"), "got:\n{output}");
    assert_eq!(code, 10);
}

#[test]
fn a_commit_this_clone_does_not_have_exits_ten() {
    let world = deployed(&[]);
    let (output, code) = world.sandbox.deplyd_stubbed(&[
        "status",
        "commit",
        "0000000000000000000000000000000000000000",
        "-A",
        "Ada",
    ]);

    assert!(output.contains("No such commit"), "got:\n{output}");
    assert_eq!(code, 10, "the same as a pull request that does not exist");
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
fn an_open_pull_request_reads_as_not_deployd_with_the_reason() {
    let world = deployed(&[]);
    world.sandbox.stub(
        "pr-103.json",
        r#"{"number":103,"title":"the third thing","state":"open","merged_at":null,
            "merge_commit_sha":null,"head":{"ref":"feature/third"}}"#,
    );

    let (output, code) =
        world
            .sandbox
            .deplyd_stubbed(&["status", "pr", "103", "-A", "Ada Lovelace"]);

    assert!(
        output.contains("NOT DEPLYD - not merged, still open"),
        "got:\n{output}"
    );
    assert!(output.contains("branch feature/third"), "got:\n{output}");
    assert_eq!(code, 3);
}
