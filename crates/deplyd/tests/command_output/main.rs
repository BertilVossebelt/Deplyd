//! The report, end to end: a real repository, a GitHub made of files, and the
//! binary driven the way a person drives it.
//!
//! These cover what only running the whole thing can: the wording, the exit codes,
//! and whether the JSON a script reads says the same as the text a person reads.

mod config_remember_and_completions;
mod escape_sequences;
mod json_output;
mod spent_rate_limit;
mod status;
mod status_pr_and_commit;
mod status_run_and_list_runs;

use status_run_and_list_runs::*;

use support::{API_WORKFLOW, Sandbox, jobs_json, merged_pr_json, runs_json};

#[path = "../support/mod.rs"]
mod support;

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

/// The same deploy, with a version endpoint set for its target.
fn with_version(world: &Deployed) {
    let settings = r#"{ "verify": [{ "target": "API", "url": "https://api.example.com/version", "field": "commit" }] }"#;
    world.sandbox.write(".deplyd.json", settings);
}

const VERSION_STUB: &str = "version-api-example-com-version.txt";
