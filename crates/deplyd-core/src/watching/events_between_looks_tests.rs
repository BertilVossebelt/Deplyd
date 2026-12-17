//! Tests for `events_between_looks.rs`.

use super::*;

#[test]
fn the_kind_in_json_is_the_dotted_name_hooks_match_on() {
    for kind in [
        Kind::DeployStarted,
        Kind::DeploySucceeded,
        Kind::DeployFailed,
    ] {
        assert_eq!(
            serde_json::to_string(&kind).unwrap(),
            format!("\"{}\"", kind.as_str())
        );
    }
    assert!(sample_event_json().contains("\"kind\":\"deploy.succeeded\""));
    assert!(sample_event_json().contains("\"environment\":\"production\""));
    // So `hooks test` shows a hook what a real deploy brings.
    assert!(sample_event_json().contains("\"targets\":[{"));
    assert!(sample_event_json().contains("\"reverted\":true"));
}

fn run(status: &str, conclusion: Option<&str>) -> RunState {
    RunState {
        label: "API".into(),
        status: status.into(),
        conclusion: conclusion.map(str::to_string),
        url: "https://example.test/run".into(),
        actor: "ada".into(),
        updated_at: "2026-11-28T14:03:00Z".into(),
    }
}

fn snapshot(runs: &[(u64, RunState)]) -> Snapshot {
    Snapshot {
        runs: runs
            .iter()
            .map(|(id, run)| {
                let key = RunKey {
                    deployment: false,
                    id: *id,
                    attempt: 1,
                };
                (key, run.clone())
            })
            .collect(),
        target_commits: BTreeMap::new(),
    }
}

#[test]
fn a_restart_announces_only_runs_updated_after_the_last_look() {
    let mut older = run("completed", Some("success"));
    older.updated_at = "2026-11-28T10:00:00Z".into();
    let mut newer = run("completed", Some("failure"));
    newer.updated_at = "2026-11-28T12:00:00Z".into();
    let look = snapshot(&[(1, older), (2, newer)]);
    let since: jiff::Timestamp = "2026-11-28T11:00:00Z".parse().unwrap();

    let baseline = baseline_before(&look, since.as_second());
    let events = changes(&baseline, &look, "");
    assert_eq!(events.len(), 1, "got {events:?}");
    assert_eq!(events[0].id, "2");
    assert_eq!(events[0].kind, Kind::DeployFailed);
}

#[test]
fn durations_are_read_the_way_people_write_them() {
    use std::time::Duration;
    assert_eq!(parse_duration("30s"), Some(Duration::from_secs(30)));
    assert_eq!(parse_duration("5m"), Some(Duration::from_secs(300)));
    assert_eq!(parse_duration("2h"), Some(Duration::from_secs(7200)));
    assert_eq!(parse_duration(" 90 "), Some(Duration::from_secs(90)));
    assert_eq!(parse_duration("1H"), Some(Duration::from_secs(3600)));
}

#[test]
fn a_duration_that_is_not_one_is_refused() {
    assert_eq!(parse_duration("soon"), None);
    assert_eq!(
        parse_duration("0s"),
        None,
        "a pause of nothing is not a pause"
    );
    assert_eq!(parse_duration(""), None);
    assert_eq!(parse_duration("5x"), None);
    assert_eq!(parse_duration("-5m"), None);
}

#[test]
fn a_duration_too_long_to_count_is_refused_not_a_panic() {
    assert_eq!(parse_duration("9999999999999999h"), None);
}

#[test]
fn nothing_happening_is_no_events() {
    let one = snapshot(&[(1, run("completed", Some("success")))]);
    assert!(changes(&one, &one, "production").is_empty());
}

#[test]
fn a_run_that_appears_unfinished_has_started() {
    let before = Snapshot::default();
    let after = snapshot(&[(1, run("in_progress", None))]);

    let events = changes(&before, &after, "production");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, Kind::DeployStarted);
    assert!(events[0].finished_at.is_empty(), "it has not finished");
}

#[test]
fn a_run_finishing_is_reported_once() {
    let before = snapshot(&[(1, run("in_progress", None))]);
    let after = snapshot(&[(1, run("completed", Some("success")))]);

    let events = changes(&before, &after, "production");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, Kind::DeploySucceeded);
    assert_eq!(events[0].actor, "ada");
    assert_eq!(events[0].finished_at, "2026-11-28T14:03:00Z");
    // Asked again with nothing new, it stays quiet.
    assert!(changes(&after, &after, "production").is_empty());
}

#[test]
fn a_short_run_seen_only_once_still_reports_how_it_ended() {
    // Polling can miss the start entirely; saying nothing is worse.
    let after = snapshot(&[(7, run("completed", Some("failure")))]);
    let events = changes(&Snapshot::default(), &after, "production");

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, Kind::DeployFailed);
    assert_eq!(events[0].id, "7");
}

#[test]
fn a_conclusion_that_is_not_failure_says_which_it_was() {
    let after = snapshot(&[(7, run("completed", Some("cancelled")))]);
    let events = changes(&Snapshot::default(), &after, "production");
    assert_eq!(events[0].title, "deploy cancelled");
}

#[test]
fn a_run_and_a_deployment_with_the_same_id_are_two_deploys() {
    let mut after = Snapshot::default();
    let run_key = RunKey {
        deployment: false,
        id: 7,
        attempt: 1,
    };
    let deployment_key = RunKey {
        deployment: true,
        id: 7,
        attempt: 1,
    };
    after
        .runs
        .insert(run_key, run("completed", Some("success")));
    after
        .runs
        .insert(deployment_key, run("completed", Some("success")));

    let events = changes(&Snapshot::default(), &after, "production");
    assert_eq!(events.len(), 2, "neither hides the other");
    assert!(events.iter().any(|event| event.deployment));
    assert!(events.iter().any(|event| !event.deployment));
}

#[test]
fn a_run_that_drops_out_and_comes_back_is_not_news_again() {
    let first = snapshot(&[(1, run("completed", Some("success")))]);
    let gone = snapshot(&[(2, run("completed", Some("success")))]);
    let back = snapshot(&[
        (1, run("completed", Some("success"))),
        (2, run("completed", Some("success"))),
    ]);

    let kept = remember(Some(first), gone);
    assert!(changes(&kept, &back, "production").is_empty());
}

#[test]
fn a_re_run_is_a_new_deploy() {
    let before = snapshot(&[(1, run("completed", Some("success")))]);
    let mut after = Snapshot::default();
    let again = RunKey {
        deployment: false,
        id: 1,
        attempt: 2,
    };
    after.runs.insert(again, run("completed", Some("success")));

    let kept = remember(Some(before), Snapshot::default());
    let events = changes(&kept, &after, "production");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, Kind::DeploySucceeded);
}

#[test]
fn what_is_remembered_is_bounded_and_drops_the_oldest() {
    let mut many = Snapshot::default();
    for id in 0..RUNS_REMEMBERED as u64 + 10 {
        let mut state = run("completed", Some("success"));
        state.updated_at = format!("2026-11-28T14:{id:05}Z");
        let key = RunKey {
            deployment: false,
            id,
            attempt: 1,
        };
        many.runs.insert(key, state);
    }

    let kept = remember(Some(many), Snapshot::default());
    assert_eq!(kept.runs.len(), RUNS_REMEMBERED);
    assert!(
        !kept.runs.keys().any(|key| key.id < 10),
        "the oldest go first"
    );
}

#[test]
fn a_held_back_deploy_is_announced_by_the_next_look() {
    let before = snapshot(&[(1, run("in_progress", None))]);
    let mut look = snapshot(&[(1, run("completed", Some("success")))]);
    let events = changes(&before, &look, "production");
    assert_eq!(events[0].kind, Kind::DeploySucceeded);

    hold_back(&mut look, &before, &events[0]);
    let kept = remember(Some(before), look);
    let next = snapshot(&[(1, run("completed", Some("success")))]);

    let again = changes(&kept, &next, "production");
    assert_eq!(again.len(), 1, "got {again:?}");
    assert_eq!(again[0].kind, Kind::DeploySucceeded);
}
