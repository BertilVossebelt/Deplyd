//! Reading GitHub: a refused or broken answer is a missed read, not an empty one.

use deplyd_core::github::{DEFAULT_LOOK_BACK, GitHub, WorkflowRequest};

use crate::support::{StubGitHub, StubJob, StubRun};

#[test]
fn a_listing_that_was_refused_is_not_an_empty_repository() {
    // The stub answers 404 for a workflow nobody set up: an error handed on as
    // an empty list. A watcher that took it for the truth would find the whole
    // repository new on its next look.
    let stub = StubGitHub::new().runs(
        "deploy-production.yml",
        &[StubRun::success(
            100,
            "2026-01-02T00:00:00Z",
            &"a".repeat(40),
        )],
    );
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());

    let found = github.runs_for_workflows(&[
        WorkflowRequest {
            index: 0,
            file: "deploy-production.yml".into(),
            look_back: DEFAULT_LOOK_BACK,
        },
        WorkflowRequest {
            index: 1,
            file: "deploy-staging.yml".into(),
            look_back: DEFAULT_LOOK_BACK,
        },
    ]);

    assert_eq!(found[0].1.len(), 1);
    assert!(
        found[1].1.is_empty(),
        "the caller still gets a list to work with"
    );
    assert!(
        github.missed_a_read(),
        "but the look is known to be incomplete"
    );
    assert!(
        !github.missed_a_read(),
        "cleared as it answers, so one failure cannot silence every look after it"
    );
}

#[test]
fn a_listing_that_answered_is_not_a_missed_read() {
    let stub = StubGitHub::new().runs(
        "deploy-production.yml",
        &[StubRun::success(
            100,
            "2026-01-02T00:00:00Z",
            &"a".repeat(40),
        )],
    );
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());

    github.runs_for_workflows(&[WorkflowRequest {
        index: 0,
        file: "deploy-production.yml".into(),
        look_back: DEFAULT_LOOK_BACK,
    }]);

    assert!(!github.missed_a_read());
}

#[test]
fn jobs_that_could_not_be_reached_are_a_missed_read() {
    let stub = StubGitHub::new().unreachable("jobs:100");
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());

    assert!(github.jobs(100).is_empty());
    assert!(github.missed_a_read());
}

#[test]
fn jobs_that_do_not_parse_are_a_missed_read() {
    let stub = StubGitHub::new().garbled("jobs:100");
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());

    assert!(github.jobs(100).is_empty());
    assert!(github.missed_a_read());
}

#[test]
fn a_run_with_more_jobs_than_one_page_is_read_to_the_last_page() {
    // A matrix can give a run more jobs than GitHub puts on one page. The deploy
    // job on the second page must not be missed.
    let first_page: Vec<StubJob> = (1..=100).map(|id| StubJob::deploy(id, "test")).collect();
    let second_page = [StubJob::deploy(101, "deploy-api")];
    let stub = StubGitHub::new()
        .jobs_page(100, 1, &first_page, 101)
        .jobs_page(100, 2, &second_page, 101);
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());

    let jobs = github.jobs(100);

    assert_eq!(jobs.len(), 101);
    assert!(jobs.iter().any(|job| job.name == "deploy-api"));
    assert!(!github.missed_a_read());
}

#[test]
fn a_log_github_no_longer_has_is_an_answer_not_a_missed_read() {
    let github = GitHub::new(Box::new(StubGitHub::new()), "acme".into(), "widgets".into());

    assert!(github.job_log(7).is_none());
    assert!(!github.missed_a_read());
}

#[test]
fn a_deployment_whose_statuses_could_not_be_reached_is_left_out_not_queued() {
    let stub = StubGitHub::new()
        .deployments("production", &[(5, &"a".repeat(40))])
        .unreachable("statuses:5");
    let github = GitHub::new(Box::new(stub), "acme".into(), "widgets".into());

    assert!(github.deployment_runs("production").is_empty());
    assert!(github.missed_a_read());
}
