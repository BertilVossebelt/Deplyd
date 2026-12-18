//! `status`: the target blocks and the lists of changes.

use crate::support::{API_WORKFLOW, Sandbox, jobs_json, runs_json};

use super::*;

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
fn more_than_three_skipped_steps_are_counted_unless_asked_for() {
    let steps = ["Lint", "Build", "Warm the cache", "Notify"];
    let world = deployed(&steps);
    let status = ["status", "pr", "101", "-A", "Ada Lovelace"];

    let (output, _) = world.sandbox.deplyd_stubbed(&status);
    assert!(output.contains("4 steps"), "got:\n{output}");
    assert!(output.contains("--show-skipped"), "got:\n{output}");
    assert!(!output.contains("Warm the cache"), "got:\n{output}");

    let shown = [&status[..], &["--show-skipped"]].concat();
    let (output, _) = world.sandbox.deplyd_stubbed(&shown);
    for step in steps {
        assert!(output.contains(step), "{step} missing from:\n{output}");
    }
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
