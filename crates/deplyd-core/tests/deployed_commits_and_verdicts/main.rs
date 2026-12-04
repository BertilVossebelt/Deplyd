//! Targets and verdicts, end to end against a real repository and a stubbed GitHub.
//!
//! Resolving what a run deployed, deciding whether a change is in it, and the
//! cross-check between log and deployment record. Only the network is stubbed.

mod cache;
mod commits;
mod copies;
mod deployed_commit;
mod git_reads;
mod github_reads;
mod merged_branch;
mod reverts;
mod sync;
mod target_jobs;
mod verdicts;
mod walk;

use deplyd_core::command_context::Context;
use deplyd_core::git::Repo;
use deplyd_core::github::{DEFAULT_LOOK_BACK, GitHub};
use deplyd_core::settings::Settings;
use deplyd_core::targets::{self};
use deplyd_core::verdict::{self};

use support::{PLAIN_WORKFLOW, Sandbox, StubGitHub, StubJob, StubRun};

#[path = "../support/mod.rs"]
mod support;

struct World {
    sandbox: Sandbox,
    repo: Repo,
}

impl World {
    fn new(label: &str, workflow: &str) -> Self {
        let sandbox = Sandbox::new(label);
        sandbox.workflow("deploy-production.yml", workflow);
        sandbox.commit("services/api/start.txt", "one", "first");
        sandbox.set_origin("acme/widgets");
        let repo = Repo::discover(&sandbox.path()).expect("a repository");
        Self { sandbox, repo }
    }

    fn context(&self, environment: &str) -> Context {
        let mut context = Context::build(
            self.repo.root(),
            Some("Ada Lovelace".to_string()),
            Settings::default(),
        )
        .expect("workflows should be readable");
        context
            .select_environment(environment)
            .expect("environment should resolve");
        context
    }
}

fn build_targets(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    runs: &[deplyd_core::github::Run],
) -> targets::TargetSet {
    targets::build(
        context,
        repo,
        github,
        runs,
        &mut deplyd_core::github::Cache::disabled(),
        |_| {},
    )
}

fn runs_for(github: &GitHub, file: &str, needs_log: bool) -> Vec<deplyd_core::github::Run> {
    let mut runs = github
        .runs_for_workflow(file, DEFAULT_LOOK_BACK)
        .expect("runs");
    for run in &mut runs {
        run.workflow_file = file.to_string();
        run.workflow_token = "deployproduction".into();
        run.needs_log = needs_log;
    }
    runs
}

fn merged_pr(number: u32, title: &str, sha: &str) -> String {
    format!(
        "{{\"number\":{number},\"title\":\"{title}\",\"state\":\"closed\",\
          \"merged_at\":\"2026-01-02T00:00:00Z\",\"merge_commit_sha\":\"{sha}\",\
          \"head\":{{\"ref\":\"feature/thing\"}}}}"
    )
}

/// A world whose deploy is at `deployed`, with one target covering services/api.
fn deployed_world(label: &str) -> (World, GitHub, Context, targets::TargetSet, String) {
    let world = World::new(label, PLAIN_WORKFLOW);
    let change = world.sandbox.commit(
        "services/api/feature.txt",
        "new",
        "feat: add a thing (#412)",
    );
    let deployed = world.sandbox.empty_commit("Merge pull request #413");

    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(300, "2026-01-05T00:00:00Z", &deployed)],
        )
        .jobs(300, &[StubJob::deploy(950, "deploy-api")])
        .pull_request(412, &merged_pr(412, "feat: add a thing", &change));

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);
    (world, github, context, set, change)
}

/// One job that plainly ships, and one that hands the work to another workflow.
const MIXED_WORKFLOW: &str = "name: Deploy production
on:
  push:
    branches: [main]
jobs:
  deploy-api:
    runs-on: ubuntu-latest
    environment:
      name: production
    steps:
      - uses: actions/checkout@v4
      - name: Build
        run: echo build
      - name: Ship
        run: echo ship
  deploy-web:
    uses: acme/shared/.github/workflows/deploy.yml@main
    secrets: inherit
";

/// A world with a change on `feature` and a `release` branch beside it, both from
/// the first commit, on `release`.
fn copy_world(label: &str) -> (World, String) {
    let world = World::new(label, PLAIN_WORKFLOW);
    world.sandbox.branch("release");
    world.sandbox.branch("feature");
    let change = world
        .sandbox
        .commit("services/api/thing.txt", "new", "feat: a thing");
    world.sandbox.switch("release");
    // Else a copy made in the same second has the same parent and the same sha.
    world
        .sandbox
        .commit("README.md", "release", "chore: start the release");
    (world, change)
}

/// The verdict on `change` with production deployed from `deployed`.
fn verdict_at(world: &World, change: &str, deployed: &str) -> verdict::PullRequestReport {
    let stub = StubGitHub::new()
        .runs(
            "deploy-production.yml",
            &[StubRun::success(310, "2026-01-05T00:00:00Z", deployed)],
        )
        .jobs(310, &[StubJob::deploy(960, "deploy-api")]);

    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());
    let context = world.context("production");
    let runs = runs_for(&github, "deploy-production.yml", false);
    let set = build_targets(&context, &world.repo, &github, &runs);
    verdict::commit_report(&context, &world.repo, &set, change)
}
