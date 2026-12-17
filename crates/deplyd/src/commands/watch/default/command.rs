//! `deplyd watch`: the loop that looks, says what changed, and stops.

use super::print;
use super::stop_when_change_is_live;
use super::watch_length_and_interval;
use super::watch_length_and_interval::WatchPlan;
use crate::command_line;
use crate::commands::hooks;
use crate::commands::status::run;
use crate::report_inputs;
use crate::terminal;
use crate::terminal::Output;
use crate::terminal::WebBase;
use deplyd_core::command_context::Context;
use deplyd_core::gateway::request_version_endpoint::Probe;
use deplyd_core::git::Repo;
use deplyd_core::github::GitHub;
use deplyd_core::targets::{self, TargetSet};
use deplyd_core::verdict;
use std::process::ExitCode;
use std::time::{Duration, Instant};

/// Polls, says what changed, and stops when it was told to. The first look is
/// the baseline: announcing everything already true would be a wall of news.
#[allow(clippy::too_many_arguments)]
pub(crate) fn watch_loop(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    probe: &dyn Probe,
    cache: &mut deplyd_core::github::Cache,
    web: &WebBase,
    options: &command_line::Options,
    depth: usize,
    first: (Vec<deplyd_core::github::Run>, TargetSet, i64),
    plan: watch_length_and_interval::WatchPlan,
    // Set when this is the detached copy, so it can stamp its own record and
    // notice when it has been asked to stop.
    mut record: Option<deplyd_core::watching::watcher_records::Watcher>,
    // Started before the first look, so time spent waiting out a refusal before
    // the loop began is already counted against it.
    deadline: Option<Instant>,
    // Set by `watch restart`: runs updated after this moment are news, not baseline.
    mut announce_after: Option<i64>,
) -> ExitCode {
    let WatchPlan {
        until,
        every,
        length: _,
    } = plan;

    // Progress chatter belongs to the first look only; repeating it every minute
    // would bury the events underneath it.
    let quiet = Output { json: true };
    let mut previous: Option<deplyd_core::watching::events_between_looks::Snapshot> = None;
    let (mut runs, mut targets, mut looked_at) = first;
    let mut hooks = context.settings.hooks.clone();
    let mut settings_unread: Option<String> = None;

    if !options.json {
        print::watch_opening(context, until.as_ref(), every, deadline.is_some());
    }

    // The first look needs one too. A stale clone has never heard of what went
    // live overnight, so the baseline reads empty and the next look, the fetched
    // one, announces the lot.
    let _ = repo.fetch_again();

    loop {
        let mut report = match deplyd_core::change_lists::status(
            repo,
            &targets.targets,
            context.author.as_deref(),
            usize::MAX,
            0,
            depth,
            deplyd_core::change_lists::ChangeOrder::Commit,
        ) {
            Ok(report) => report,
            Err(error) => terminal::stop(&error.to_string(), &[]),
        };
        if context.group_merged_commits() {
            report.group_merged_pull_requests(
                repo,
                &targets.targets,
                context.sync_branches(),
                github,
                cache,
            );
        }

        // Asked before the events: a refused look saw an empty GitHub, and
        // treating that as the truth reports everything gone, then new.
        if let Some(wait) = github.rate_limited() {
            let wait = wait.max(Duration::from_secs(60));
            if !options.json {
                print::watch_paused(wait);
            }
            if let Some(reason) = wait_without_going_quiet(wait, &mut record, deadline) {
                // Time moved on while GitHub refused, so the last verdict may be out of date.
                let code = match until {
                    Some(_) => ExitCode::from(verdict::exit_code(verdict::Status::Uncertain)),
                    None => ExitCode::SUCCESS,
                };
                return finished(record.as_mut(), options.json, reason, code);
            }
            github.forget();
            let _ = repo.fetch_again();
            looked_at = deplyd_core::watching::watcher_records::now();
            runs = report_inputs::collect_runs(context, github, &quiet);
            targets = targets::build(context, repo, github, &runs, cache, |_| {});
            targets::add_concerns(&mut targets, &runs, github);
            deplyd_core::targets::ask_servers(context, probe, &mut targets);
            cache.save();
            continue;
        }

        let snapshot = snapshot_of(&runs, &targets, &report);
        // A look that could not read is neither news nor a baseline.
        let whole = look_was_whole(github, repo);
        if whole && let Some(since) = announce_after.take() {
            previous = Some(
                deplyd_core::watching::events_between_looks::baseline_before(&snapshot, since),
            );
        }
        if whole && let Some(before) = &previous {
            // Read every look, so hooks added or removed since the watcher
            // started count too.
            hooks::reread_hooks(&mut hooks, &mut settings_unread);
            for mut event in deplyd_core::watching::events_between_looks::changes(
                before,
                &snapshot,
                &context.environment,
            ) {
                let wanted = options.json || !hooks.is_empty();
                if wanted
                    && event.kind
                        == deplyd_core::watching::events_between_looks::Kind::DeploySucceeded
                {
                    event.targets =
                        what_run_brought(context, repo, github, cache, web, &runs, &event);
                }
                print::watch_event(&event, options.json, web);
                hooks::kick_hooks(&hooks, &event, &mut record, options.json);
            }
        }
        if whole {
            previous = Some(deplyd_core::watching::events_between_looks::remember(
                previous.take(),
                snapshot,
            ));
        }
        if whole && let Some(watcher) = record.as_mut() {
            watcher.last_look = Some(looked_at);
        }

        // Stamped every look, and the same look picks up whatever another
        // process wrote - which is how being asked to stop arrives.
        if let Some(watcher) = record.as_mut()
            && watcher.beat()
        {
            let code = stop_when_change_is_live::watch_exit_code(
                context,
                repo,
                github,
                &targets,
                until.as_ref(),
            );
            return finished(record.as_mut(), options.json, "asked to stop", code);
        }

        // Asked after the events, so the run that carried a change is reported
        // before the watcher exits on it.
        if let Some((code, reason)) =
            stop_when_change_is_live::watch_reached(context, repo, github, &targets, until.as_ref())
        {
            if !options.json {
                print::watch_closing(reason);
            }
            if let Some(watcher) = record.as_mut() {
                watcher.mark_stopped();
            }
            return code;
        }
        if deadline.is_some_and(|end| Instant::now() >= end) {
            let code = stop_when_change_is_live::watch_exit_code(
                context,
                repo,
                github,
                &targets,
                until.as_ref(),
            );
            return finished(record.as_mut(), options.json, "time is up", code);
        }

        // Never sleep past the deadline: --for 30s with --every 5m should stop at
        // thirty seconds, not five minutes.
        let pause = match deadline {
            Some(end) => every.min(end.saturating_duration_since(Instant::now())),
            None => every,
        };
        std::thread::sleep(pause);

        // Everything memoised is from the last look, and a watcher that trusted
        // it would report nothing for as long as it ran.
        github.forget();
        let _ = repo.fetch_again();
        looked_at = deplyd_core::watching::watcher_records::now();
        runs = report_inputs::collect_runs(context, github, &quiet);
        targets = targets::build(context, repo, github, &runs, cache, |_| {});
        targets::add_concerns(&mut targets, &runs, github);
        deplyd_core::targets::ask_servers(context, probe, &mut targets);
        cache.save();
    }
}

/// What a run the watcher saw succeed brought, for its event. None when it cannot
/// be told whole: the allowance ran out, or the run deployed no known target.
fn what_run_brought(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    cache: &mut deplyd_core::github::Cache,
    web: &WebBase,
    runs: &[deplyd_core::github::Run],
    event: &deplyd_core::watching::events_between_looks::Event,
) -> Option<Vec<verdict::RunTargetJson>> {
    let run_id: u64 = event.id.parse().ok()?;
    let position = runs
        .iter()
        .position(|run| run.id == run_id && run.from_deployment == event.deployment)?;
    let author = context.author.as_deref();
    let (deployed, earlier, lists) =
        run::changes_of_run(context, repo, github, cache, runs, position, author, |_| {});
    // A refused look reads as nothing deployed. The next look pauses for it.
    if github.rate_limited().is_some() || deployed.targets.is_empty() {
        return None;
    }
    Some(run::run_targets_json(
        repo, web, &deployed, &earlier, &lists,
    ))
}

/// Waits, without going quiet.
///
/// A rate limit can pause a watcher for the best part of an hour, and a record
/// unstamped for three intervals reads as `Lost` - which `watchers stop` then
/// refuses as "not running". So the wait is taken in slices.
pub(crate) fn wait_without_going_quiet(
    wait: Duration,
    record: &mut Option<deplyd_core::watching::watcher_records::Watcher>,
    deadline: Option<Instant>,
) -> Option<&'static str> {
    const SLICE: Duration = Duration::from_secs(5);

    let until = Instant::now() + wait;
    loop {
        if deadline.is_some_and(|end| Instant::now() >= end) {
            return Some("time is up");
        }
        if let Some(watcher) = record.as_mut()
            && watcher.beat()
        {
            return Some("asked to stop");
        }

        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        std::thread::sleep(SLICE.min(left));
    }
}

/// Waits until the watcher this one replaces has stopped, and says whether this
/// one was asked to stop in the meantime.
pub(crate) fn wait_until_replaced_watcher_stops(
    replaced: &str,
    watcher: &mut deplyd_core::watching::watcher_records::Watcher,
) -> bool {
    let still_live =
        || deplyd_core::watching::watcher_records::find(replaced).is_ok_and(|old| old.is_live());
    while still_live() {
        if watcher.beat() {
            return true;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    false
}

/// The one way out of the loop, so a record cannot be left saying "running" for
/// a watcher that finished. Ending on `--for` otherwise reads as "went quiet",
/// which is what a crash says.
pub(crate) fn finished(
    record: Option<&mut deplyd_core::watching::watcher_records::Watcher>,
    json: bool,
    reason: &str,
    code: ExitCode,
) -> ExitCode {
    if !json {
        print::watch_closing(reason);
    }
    if let Some(watcher) = record {
        watcher.mark_stopped();
    }
    code
}

/// Whether the look just taken saw everything it reports on. A refused listing
/// arrives as no runs at all, and absorbed as the state of the world that makes
/// the next look find the whole repository new - one hook run per commit. Asked
/// once a look, so one failure cannot silence the next. A failed `git log` reads
/// as nothing live in the same way.
fn look_was_whole(github: &GitHub, repo: &Repo) -> bool {
    // Both asked, so neither miss is left over for the next look.
    let github_whole = !github.missed_a_read();
    let repo_whole = !repo.missed_a_read();
    github_whole && repo_whole
}

/// One look, in the shape the differ compares.
fn snapshot_of(
    runs: &[deplyd_core::github::Run],
    targets: &TargetSet,
    report: &deplyd_core::change_lists::Status,
) -> deplyd_core::watching::events_between_looks::Snapshot {
    let label_for = |run: &deplyd_core::github::Run| {
        targets
            .targets
            .iter()
            .find(|target| {
                let from_deployment = target.sha_source == targets::ShaSource::Deployment;
                target.run_id == run.id && from_deployment == run.from_deployment
            })
            .map(|target| target.label.clone())
            .unwrap_or_else(|| run.workflow_file.clone())
    };

    deplyd_core::watching::events_between_looks::Snapshot {
        runs: runs
            .iter()
            .map(|run| {
                let key = deplyd_core::watching::events_between_looks::RunKey {
                    deployment: run.from_deployment,
                    id: run.id,
                    attempt: run.run_attempt,
                };
                (
                    key,
                    deplyd_core::watching::events_between_looks::RunState {
                        label: label_for(run),
                        status: run.status.clone(),
                        conclusion: run.conclusion.clone(),
                        url: run.html_url.clone(),
                        actor: run.actor(),
                        updated_at: run.updated_at.clone(),
                    },
                )
            })
            .collect(),
        live: report
            .live
            .iter()
            .map(|entry| {
                (
                    entry.sha.clone(),
                    deplyd_core::watching::events_between_looks::LiveChange {
                        id: entry.id.clone(),
                        title: entry.title.clone(),
                        author: entry.author.clone(),
                        label: entry.label.clone(),
                    },
                )
            })
            .collect(),
    }
}
