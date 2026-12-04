//! `status run` and `list runs`.

use crate::support::{jobs_json, runs_json};

use super::*;

/// The same repository with a second deploy, run 501, that ships the change after.
pub(super) fn deployed_twice() -> Deployed {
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
fn recent_runs_are_listed_newest_first() {
    let world = deployed_twice();
    let (output, code) = world.sandbox.deplyd_stubbed(&["list", "runs"]);

    let newer = output.find("501").expect(&output);
    let older = output.find("500").expect(&output);
    assert!(newer < older, "got:\n{output}");
    assert!(output.contains("status run <id>"), "got:\n{output}");
    assert_eq!(code, 0);
}
