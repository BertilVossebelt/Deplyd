//! What changed between two looks at the same repository.
//!
//! Nothing here polls, waits or prints, which is what makes the deciding part
//! of watching testable without a network or a clock.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::verdict::{ChangeReport, RunTargetJson};

/// A deploy run, as far as the last look could tell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunState {
    pub label: String,
    /// GitHub's own words: queued, in_progress, completed.
    pub status: String,
    /// Only once completed: success, failure, cancelled, and the rest.
    pub conclusion: Option<String>,
    pub url: String,
    /// Who started it, as GitHub names them.
    pub actor: String,
    pub updated_at: String,
}

impl RunState {
    fn finished(&self) -> bool {
        self.status == "completed"
    }

    fn went_well(&self) -> bool {
        self.conclusion.as_deref() == Some("success")
    }
}

/// A change that is live, kept by commit so two looks can be compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveChange {
    /// "PR #412", or a short sha.
    pub id: String,
    pub title: String,
    pub author: String,
    pub label: String,
}

/// A run, or a deployment made outside Actions. Their ids come from separate
/// counters, so the id alone could name both. A re-run keeps its id, so the
/// attempt tells it apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RunKey {
    pub deployment: bool,
    pub id: u64,
    pub attempt: u64,
}

/// How many runs a watcher keeps in mind after they leave the list GitHub returns.
pub const RUNS_REMEMBERED: usize = 500;

/// One look at the repository. Ordered maps, so two looks compare in the same
/// order every time.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub runs: BTreeMap<RunKey, RunState>,
    pub live: BTreeMap<String, LiveChange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Kind {
    #[serde(rename = "deploy.started")]
    DeployStarted,
    #[serde(rename = "deploy.succeeded")]
    DeploySucceeded,
    #[serde(rename = "deploy.failed")]
    DeployFailed,
    #[serde(rename = "change.live")]
    ChangeLive,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::DeployStarted => "deploy.started",
            Kind::DeploySucceeded => "deploy.succeeded",
            Kind::DeployFailed => "deploy.failed",
            Kind::ChangeLive => "change.live",
        }
    }
}

/// Something that happened between two looks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub kind: Kind,
    /// Which environment the watcher looks at, like "production". Empty when the
    /// repository has none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub environment: String,
    /// Which target it concerns.
    pub label: String,
    /// A run id, a pull request number, or a short sha.
    pub id: String,
    pub title: String,
    pub url: String,
    /// Empty for a deploy, which is nobody's in particular.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub author: String,
    /// Who started a deploy run on GitHub. Empty for a change.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub actor: String,
    /// When a deploy finished. Empty while it runs, and for a change.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub finished_at: String,
    /// What a successful deploy brought, per target. The watcher fills it in,
    /// since it takes a look at the history that deciding the event does not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub targets: Option<Vec<RunTargetJson>>,
    /// The id is a deployment's rather than a run's.
    #[serde(skip)]
    pub deployment: bool,
}

/// What is new in `after` that was not in `before`.
///
/// A first look has nothing to compare against, so the caller keeps that one as a
/// baseline rather than announcing the whole world as news.
pub fn changes(before: &Snapshot, after: &Snapshot, environment: &str) -> Vec<Event> {
    let mut events = Vec::new();

    for (key, now) in &after.runs {
        match before.runs.get(key) {
            // Announced by where it has got to: a poll can miss the start of
            // a short run.
            None => events.push(run_event(*key, now, true, environment)),
            Some(was) if !was.finished() && now.finished() => {
                events.push(run_event(*key, now, false, environment))
            }
            Some(_) => {}
        }
    }

    for (sha, change) in &after.live {
        if !before.live.contains_key(sha) {
            events.push(Event {
                kind: Kind::ChangeLive,
                environment: environment.to_string(),
                label: change.label.clone(),
                id: change.id.clone(),
                title: change.title.clone(),
                url: String::new(),
                author: change.author.clone(),
                actor: String::new(),
                finished_at: String::new(),
                targets: None,
                deployment: false,
            });
        }
    }

    events
}

/// The snapshot the next look is compared with: `after`, plus the runs `before`
/// knew that `after` no longer lists, so a run coming back into view is not news.
pub fn remember(before: Option<Snapshot>, mut after: Snapshot) -> Snapshot {
    let Some(before) = before else {
        return after;
    };
    for (key, state) in before.runs {
        after.runs.entry(key).or_insert(state);
    }

    let excess = after.runs.len().saturating_sub(RUNS_REMEMBERED);
    if excess > 0 {
        let mut by_age: Vec<(String, RunKey)> = after
            .runs
            .iter()
            .map(|(key, state)| (state.updated_at.clone(), *key))
            .collect();
        by_age.sort();
        for (_, key) in by_age.into_iter().take(excess) {
            after.runs.remove(&key);
        }
    }
    after
}

/// A first look without the runs updated after `since`, a moment in seconds, so
/// comparing the look with it announces those runs and nothing else.
pub fn baseline_before(snapshot: &Snapshot, since: i64) -> Snapshot {
    let mut baseline = snapshot.clone();
    baseline.runs.retain(|_, state| {
        let updated = state.updated_at.parse::<jiff::Timestamp>();
        !updated.is_ok_and(|at| at.as_second() > since)
    });
    baseline
}

fn run_event(key: RunKey, state: &RunState, first_seen: bool, environment: &str) -> Event {
    let kind = match (state.finished(), state.went_well()) {
        (false, _) => Kind::DeployStarted,
        (true, true) => Kind::DeploySucceeded,
        (true, false) => Kind::DeployFailed,
    };
    let title = match (first_seen, kind) {
        (_, Kind::DeployStarted) => "deploy started".to_string(),
        (_, Kind::DeploySucceeded) => "deploy succeeded".to_string(),
        (_, Kind::DeployFailed) => match state.conclusion.as_deref() {
            Some(word) if word != "failure" => format!("deploy {word}"),
            _ => "deploy failed".to_string(),
        },
        (_, Kind::ChangeLive) => unreachable!("a run is not a change"),
    };

    Event {
        kind,
        environment: environment.to_string(),
        label: state.label.clone(),
        id: key.id.to_string(),
        title,
        url: state.url.clone(),
        author: String::new(),
        actor: state.actor.clone(),
        finished_at: if state.finished() {
            state.updated_at.clone()
        } else {
            String::new()
        },
        targets: None,
        deployment: key.deployment,
    }
}

/// "30s", "5m", "2h", or a bare number of seconds. None for anything else,
/// including zero, which would be a loop with no pause in it.
pub fn parse_duration(text: &str) -> Option<std::time::Duration> {
    let text = text.trim().to_lowercase();
    let (digits, each) = match text.chars().last()? {
        's' => (&text[..text.len() - 1], 1),
        'm' => (&text[..text.len() - 1], 60),
        'h' => (&text[..text.len() - 1], 3600),
        '0'..='9' => (&text[..], 1),
        _ => return None,
    };
    let value: u64 = digits.trim().parse().ok()?;
    let seconds = value.checked_mul(each)?;
    (value > 0).then(|| std::time::Duration::from_secs(seconds))
}

/// Which commits of a snapshot are live. Used by a watcher told to wait for one.
pub fn is_live(snapshot: &Snapshot, sha: &str) -> bool {
    snapshot.live.contains_key(sha)
}

/// One made-up event, shaped exactly like a real one, for `hooks test`. Waiting
/// for a real deploy is a poor way to learn the field is called `label`.
pub fn sample_event_json() -> String {
    let web = "https://github.com/acme/widgets";
    let change = |id: &str, title: &str, author: &str, commit: &str, reverted: bool| {
        let url = match id.strip_prefix("PR #") {
            Some(number) => format!("{web}/pull/{number}"),
            None => format!("{web}/commit/{commit}"),
        };
        ChangeReport {
            label: "API".to_string(),
            author: author.to_string(),
            id: id.to_string(),
            title: title.to_string(),
            commit: commit.to_string(),
            url,
            reverted,
        }
    };
    let changes = vec![
        change(
            "PR #412",
            "feat(billing): add invoice export endpoint (#412) ACME-101",
            "Ada Lovelace",
            "4f2a9c1",
            false,
        ),
        change(
            "PR #415",
            "fix(billing): round totals per line (#415)",
            "Grace Hopper",
            "8d01e7b",
            true,
        ),
        change(
            "PR #418",
            "chore(deps): update dependency serde to 1.0.228 (#418)",
            "renovate[bot]",
            "c3b5a90",
            false,
        ),
        change(
            "1e9f0aa",
            "Fix a typo in the error page",
            "Alan Turing",
            "1e9f0aa",
            false,
        ),
    ];

    let event = Event {
        kind: Kind::DeploySucceeded,
        environment: "production".to_string(),
        label: "API".to_string(),
        id: "10234567890".to_string(),
        title: "deploy succeeded".to_string(),
        url: format!("{web}/actions/runs/10234567890"),
        author: String::new(),
        actor: "ada".to_string(),
        finished_at: "2026-11-28T14:03:00Z".to_string(),
        targets: Some(vec![RunTargetJson {
            label: "API".to_string(),
            commit: "4f2a9c1e0b7d".to_string(),
            previous_commit: Some("77c0d2a91f3e".to_string()),
            previous_run_id: Some(10234500000),
            changes: Some(changes),
        }]),
        deployment: false,
    };
    serde_json::to_string(&event).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kind_in_json_is_the_dotted_name_hooks_match_on() {
        for kind in [
            Kind::DeployStarted,
            Kind::DeploySucceeded,
            Kind::DeployFailed,
            Kind::ChangeLive,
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

    fn snapshot(runs: &[(u64, RunState)], live: &[(&str, &str)]) -> Snapshot {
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
            live: live
                .iter()
                .map(|(sha, id)| {
                    (
                        (*sha).to_string(),
                        LiveChange {
                            id: (*id).to_string(),
                            title: "a change".into(),
                            author: "Ada".into(),
                            label: "API".into(),
                        },
                    )
                })
                .collect(),
        }
    }

    #[test]
    fn a_restart_announces_only_runs_updated_after_the_last_look() {
        let mut older = run("completed", Some("success"));
        older.updated_at = "2026-11-28T10:00:00Z".into();
        let mut newer = run("completed", Some("failure"));
        newer.updated_at = "2026-11-28T12:00:00Z".into();
        let look = snapshot(&[(1, older), (2, newer)], &[("abc1234", "PR #1")]);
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
        let one = snapshot(
            &[(1, run("completed", Some("success")))],
            &[("aaa", "PR #1")],
        );
        assert!(changes(&one, &one, "production").is_empty());
    }

    #[test]
    fn a_run_that_appears_unfinished_has_started() {
        let before = Snapshot::default();
        let after = snapshot(&[(1, run("in_progress", None))], &[]);

        let events = changes(&before, &after, "production");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, Kind::DeployStarted);
        assert!(events[0].finished_at.is_empty(), "it has not finished");
    }

    #[test]
    fn a_run_finishing_is_reported_once() {
        let before = snapshot(&[(1, run("in_progress", None))], &[]);
        let after = snapshot(&[(1, run("completed", Some("success")))], &[]);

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
        let after = snapshot(&[(7, run("completed", Some("failure")))], &[]);
        let events = changes(&Snapshot::default(), &after, "production");

        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, Kind::DeployFailed);
        assert_eq!(events[0].id, "7");
    }

    #[test]
    fn a_conclusion_that_is_not_failure_says_which_it_was() {
        let after = snapshot(&[(7, run("completed", Some("cancelled")))], &[]);
        let events = changes(&Snapshot::default(), &after, "production");
        assert_eq!(events[0].title, "deploy cancelled");
    }

    #[test]
    fn a_change_appearing_live_is_an_event() {
        let before = snapshot(&[], &[("aaa", "PR #1")]);
        let after = snapshot(&[], &[("aaa", "PR #1"), ("bbb", "PR #2")]);

        let events = changes(&before, &after, "production");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, Kind::ChangeLive);
        assert_eq!(events[0].id, "PR #2");
        assert_eq!(events[0].author, "Ada");
        assert_eq!(events[0].environment, "production");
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
    fn a_change_dropping_out_is_not_an_event() {
        // A narrower -E or a rolled back deploy can shrink the list. Announcing
        // that would read as "your change was undone".
        let before = snapshot(&[], &[("aaa", "PR #1"), ("bbb", "PR #2")]);
        let after = snapshot(&[], &[("aaa", "PR #1")]);
        assert!(changes(&before, &after, "production").is_empty());
    }

    #[test]
    fn a_run_that_drops_out_and_comes_back_is_not_news_again() {
        let first = snapshot(&[(1, run("completed", Some("success")))], &[]);
        let gone = snapshot(&[(2, run("completed", Some("success")))], &[]);
        let back = snapshot(
            &[
                (1, run("completed", Some("success"))),
                (2, run("completed", Some("success"))),
            ],
            &[],
        );

        let kept = remember(Some(first), gone);
        assert!(changes(&kept, &back, "production").is_empty());
    }

    #[test]
    fn a_re_run_is_a_new_deploy() {
        let before = snapshot(&[(1, run("completed", Some("success")))], &[]);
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
}
