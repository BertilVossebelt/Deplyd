//! Checks the guard, parses arguments, dispatches. The work lives in
//! `deplyd-core`, which cannot print.

mod command_line;
mod commands;
mod report_inputs;
mod terminal;

use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::Parser;

use deplyd_core::command_context::Context;
use deplyd_core::gateway::check_the_guard;
use deplyd_core::settings::{Settings, settings_path};
use deplyd_core::targets;

use crate::command_line::{
    Change, Cli, Command, ConfigAction, ListWhat, StartupAction, WatchAction,
};
use crate::commands::completions;
use crate::commands::config;
use crate::commands::hooks;
use crate::commands::list;
use crate::commands::list::runs;
use crate::commands::status;
use crate::commands::status::run;
use crate::commands::status::verdict;
use crate::commands::watch;
use crate::terminal::Output;

const GITHUB_API: &str = "https://api.github.com";
/// Where deplyd itself is published, for the update check and the two signposts.
const DEPLYD_OWNER: &str = "BertilVossebelt";
const DEPLYD_NAME: &str = "Deplyd";
const DEPLYD_RAW: &str = "https://raw.githubusercontent.com/BertilVossebelt/Deplyd/main";

fn main() -> ExitCode {
    // A weakened build must not reach a repository at all. Microseconds.
    if let Some(code) = refuse_if_guard_is_broken() {
        return code;
    }

    let parsed = match Cli::try_parse() {
        Ok(parsed) => parsed,
        Err(error) => return command_line::explain_typing_mistake(error),
    };

    let command = parsed.command;
    let options = command.options();

    // The copy doing the watching, before it can stop for any reason. A record
    // that says running after its process has left is worse than no record:
    // `list watchers` shows it, `watch stop` waits on it, and nothing comes.
    if let Command::Watch {
        watcher_id: Some(id),
        ..
    } = &command
    {
        let id = id.clone();
        terminal::before_leaving(move || {
            // Read again rather than kept: what is on disk by now is what
            // other processes have been told, and it is that copy being closed.
            if let Ok(mut record) = deplyd_core::watching::watcher_records::find(&id) {
                record.mark_stopped();
            }
        });
    }
    let output = Output { json: options.json };

    match &command {
        Command::Check => {
            commands::show_self_check();
            return ExitCode::SUCCESS;
        }
        Command::Quota => {
            return commands::show_quota();
        }
        // What the machine calls at login, before anything else: there is no
        // terminal to talk to and no repository to open.
        Command::Watch {
            action:
                Some(WatchAction::Startup {
                    action: StartupAction::Run { id },
                }),
            ..
        } => {
            return watch::run_at_startup(id.as_deref());
        }
        Command::Watch {
            action: Some(WatchAction::Start { id }),
            ..
        } => {
            watch::run_boot_entry(id.as_deref());
            return ExitCode::SUCCESS;
        }
        Command::Uninstall => {
            commands::show_uninstall();
            return ExitCode::SUCCESS;
        }
        Command::Update => {
            commands::show_update();
            return ExitCode::SUCCESS;
        }
        Command::Completions { shell } => {
            let mut built = <Cli as clap::CommandFactory>::command();
            completions::emit(*shell, &mut built);
            return ExitCode::SUCCESS;
        }
        _ => {}
    }

    if let Command::Watch {
        action:
            Some(
                action @ (WatchAction::Stop { .. }
                | WatchAction::Restart { .. }
                | WatchAction::Log { .. }),
            ),
        ..
    } = &command
    {
        watch::watchers(action);
        return ExitCode::SUCCESS;
    }

    if let Command::List {
        what: ListWhat::Watchers,
        ..
    } = &command
    {
        // Housekeeping first, so what the list counts as hidden is
        // what is actually still there.
        deplyd_core::watching::watcher_records::tidy();
        commands::list::watchers(
            &deplyd_core::watching::watcher_records::all(),
            &deplyd_core::watching::startup_items::all(),
        );
        return ExitCode::SUCCESS;
    }

    let mut settings = match Settings::read(&settings_path()) {
        Ok(settings) => settings,
        Err(why) => terminal::stop(&why, &["Fix or remove the file, then try again.".into()]),
    };

    if let Command::Hooks { action } = &command {
        hooks::hooks(&mut settings, action);
        return ExitCode::SUCCESS;
    }

    if let Command::Remember { what, value } = &command {
        commands::remember(&mut settings, what.as_deref(), value.as_deref());
        return ExitCode::SUCCESS;
    }

    if let Command::List {
        what: ListWhat::Hooks,
        ..
    } = &command
    {
        commands::list::hooks(&settings.hooks);
        return ExitCode::SUCCESS;
    }

    let repo = report_inputs::open_repo(&options.repo_path, &settings);

    if matches!(
        command,
        Command::List {
            what: ListWhat::Authors,
            ..
        }
    ) {
        list::authors(&repo);
        return ExitCode::SUCCESS;
    }

    // Before the author is resolved: a tab press must not error on a missing name.
    if let Command::Complete { what, .. } = &command {
        completions::complete(&repo, &settings, what.as_deref());
        return ExitCode::SUCCESS;
    }

    let author = report_inputs::author_for(&command, &options, &settings, &repo);

    // The flag beats the kept default beats the built-in.
    let depth = options
        .depth
        .or(settings.depth)
        .map(|value| value as usize)
        .unwrap_or(deplyd_core::change_lists::DEFAULT_DEPTH);
    let take = options
        .take
        .or(settings.take)
        .unwrap_or(command_line::DEFAULT_TAKE);
    let skip = options.skip.or(settings.skip).unwrap_or(0);
    let order = options.sort.or(settings.sort).unwrap_or_default();

    let mut context = match Context::build(repo.root(), author.clone(), settings.clone()) {
        Ok(context) => context,
        Err(error) => report_inputs::build_from_deployments(&repo, author, settings, error),
    };
    if let Some(look_back) = options.look_back {
        context.look_back = look_back;
    }

    if matches!(
        command,
        Command::List {
            what: ListWhat::Environments,
            ..
        }
    ) {
        list::environments(&context);
        return ExitCode::SUCCESS;
    }

    // Before an environment is chosen, which such a repo may well reject.
    if matches!(
        command,
        Command::Config {
            action: Some(ConfigAction::Init { .. }),
            ..
        }
    ) {
        commands::config::init::run(&context, &repo, options.force);
        return ExitCode::SUCCESS;
    }

    if let Err(error) = context.select_environment(options.environment.as_deref().unwrap_or("")) {
        report_inputs::stop_for_context(&error);
    }

    if matches!(command, Command::Config { action: None, .. }) {
        config::config(&context);
        return ExitCode::SUCCESS;
    }

    // --- needs GitHub ---------------------------------------------------------------

    // Read the argument first: a typo in it is worth saying before a missing
    // credential is.
    let verb = command.name();
    let run_id = match &command {
        Command::Status {
            change: Some(Change::Run { id }),
            ..
        } => Some(command_line::read_run_id_or_stop(id.as_ref())),
        _ => None,
    };
    let change_to_check = match &command {
        Command::Status {
            change: Some(Change::Run { .. }),
            ..
        } => None,
        Command::Status { change, .. } => change
            .as_ref()
            .map(|change| command_line::ChangeToCheck::from_arguments(change, verb)),
        Command::Watch { action, .. } => action
            .as_ref()
            .and_then(WatchAction::change)
            .map(|change| command_line::ChangeToCheck::from_arguments(&change, verb)),
        _ => None,
    };

    // Read here, with the other arguments and before any request: a typo in a
    // duration is the user's to fix, and finding out after a round trip is worse.
    let watch_plan = match &command {
        Command::Watch {
            duration, every, ..
        } => Some(watch::default::WatchPlan::read(
            change_to_check.clone(),
            duration.as_deref(),
            every.as_deref(),
            context.settings.watch_every,
        )),
        _ => None,
    };

    // Before GitHub is opened at all: the child does the looking, so a parent
    // that took the first look would spend the allowance twice. watcher_id is
    // what tells child from parent - without it the child backgrounds itself
    // again, and deplyd spawns until something stops it.
    if let (
        true,
        Command::Watch {
            at_login,
            at_boot,
            startup_id,
            ..
        },
        Some(plan),
    ) = (command_line::should_detach(&command), &command, &watch_plan)
    {
        // Registered first: a watch that cannot be written into the startup
        // folder should say so before one runs that will not come back.
        let mut startup_id = startup_id.clone().unwrap_or_default();
        if *at_login || *at_boot {
            match watch::default::register_at_start(&repo, *at_boot) {
                Ok(id) => startup_id = id,
                Err(why) => terminal::stop(&why, &["Nothing was started.".into()]),
            }
        }
        return watch::default::start_in_background(&context, &repo, plan, startup_id);
    }

    let (github, slug, web) = report_inputs::open_github(&repo);
    let mut cache = deplyd_core::github::Cache::open(&slug.0, &slug.1);

    output.note(&format!(
        "Inspecting {}deploys...",
        context.environment_phrase()
    ));

    if matches!(
        command,
        Command::List {
            what: ListWhat::Runs { .. },
            ..
        }
    ) {
        return runs::list_runs(&context, &repo, &github, &output);
    }

    if let Some(run_id) = run_id {
        return run::report_run(&context, &repo, &github, &mut cache, &web, &output, run_id);
    }

    // Both made before the first look, which can itself be refused and waited
    // out: a deadline created afterwards would not count that wait.
    let running_as = match &command {
        Command::Watch { watcher_id, .. } => watcher_id.clone(),
        _ => None,
    };
    let mut record = running_as
        .as_deref()
        .and_then(|id| deplyd_core::watching::watcher_records::find(id).ok());

    // A restarted watcher starts before the one it replaces has gone. Two
    // looking at once would kick every hook twice.
    let replaces = match &command {
        Command::Watch { replaces, .. } => replaces.clone(),
        _ => None,
    };
    // Before a whole look there is no verdict to exit on.
    let no_answer = match &watch_plan {
        Some(plan) if plan.until.is_some() => ExitCode::from(2),
        _ => ExitCode::SUCCESS,
    };
    if let (Some(replaces), Some(watcher)) = (replaces.as_deref(), record.as_mut())
        && watch::default::wait_until_replaced_watcher_stops(replaces, watcher)
    {
        return watch::default::finished(record.as_mut(), options.json, "asked to stop", no_answer);
    }
    // What the replaced watcher did not see is announced rather than absorbed.
    let announce_after = replaces
        .as_deref()
        .and_then(|replaced| deplyd_core::watching::watcher_records::find(replaced).ok())
        .and_then(|old| old.announce_runs_after(deplyd_core::watching::watcher_records::now()));
    let deadline = watch_plan
        .as_ref()
        .and_then(|plan| plan.length)
        .map(|length| Instant::now() + length);

    // Retried rather than abandoned when a watcher is doing the looking. A
    // refused request answers empty, and "no targets, nothing live" reads as a
    // fact about the repository when it is not - while exiting here would kill a
    // watcher that started at boot into a spent allowance.
    let (runs, mut targets, looked_at) = loop {
        let looked_at = deplyd_core::watching::watcher_records::now();
        let runs = report_inputs::collect_runs(&context, &github, &output);
        let targets = targets::build(&context, &repo, &github, &runs, &mut cache, |line| {
            output.note(line)
        });
        cache.save();
        for (label, why) in &targets.unreadable {
            output.note(&format!("  could not read {label}: {why}"));
        }
        if !targets.missing.is_empty() {
            let message = format!(
                "  left out {}: not deployed in the last {} successful run(s)",
                targets.missing.join(", "),
                targets.runs_examined
            );
            output.note(&message);
            if context.look_back < deplyd_core::github::MOST_LOOK_BACK {
                let further = (context.look_back * 2).min(deplyd_core::github::MOST_LOOK_BACK);
                let hint = format!(
                    "  use --look-back {further} to look further back, or set lookBack in .deplyd.json"
                );
                output.note(&hint);
            }
        }

        let Some(wait) = github.rate_limited() else {
            break (runs, targets, looked_at);
        };

        if watch_plan.is_none() {
            report_inputs::stop_for_spent_allowance(wait);
        }

        // The same floor the loop uses: without it a reset almost due gives a
        // one second wait, and this becomes a tight retry against the refusal.
        let wait = wait.max(Duration::from_secs(60));
        if !options.json {
            watch::default::watch_paused(wait);
        }
        // Measured against the deadline the whole watch shares, so waiting out
        // a refusal spends the time it was given rather than adding to it.
        if let Some(reason) = watch::default::wait_without_going_quiet(wait, &mut record, deadline)
        {
            return watch::default::finished(record.as_mut(), options.json, reason, no_answer);
        }
        github.forget();
    };

    if targets.targets.is_empty() {
        report_inputs::stop_for_no_targets(&context, &targets, runs.len());
    }

    // Worked out before anything prints, because the JSON path needs it too.
    targets::add_concerns(&mut targets, &runs, &github);
    let probe = report_inputs::open_probe();
    deplyd_core::targets::ask_servers(&context, probe.as_ref(), &mut targets);

    if let Some(plan) = watch_plan {
        return watch::default::watch_loop(
            &context,
            &repo,
            &github,
            probe.as_ref(),
            &mut cache,
            &web,
            &options,
            depth,
            (runs, targets, looked_at),
            plan,
            record,
            deadline,
            announce_after,
        );
    }

    match change_to_check {
        Some(change) => verdict::report_change(
            &context,
            &repo,
            &github,
            &mut cache,
            &web,
            &options,
            (&runs, &targets),
            &change,
        ),
        None => status::default::report_status(
            &context,
            &repo,
            &github,
            &mut cache,
            &web,
            &output,
            &options,
            &targets,
            (depth, take, skip),
            order,
        ),
    }
}

fn refuse_if_guard_is_broken() -> Option<ExitCode> {
    let failures = check_the_guard::failures();
    if failures.is_empty() {
        return None;
    }

    anstream::eprintln!();
    anstream::eprintln!("Refused: deplyd's read-only guard is not intact in this build.");
    anstream::eprintln!();
    for failure in &failures {
        anstream::eprintln!("  {}", failure.name);
        for line in failure.detail.lines() {
            anstream::eprintln!("    {line}");
        }
    }
    anstream::eprintln!();
    anstream::eprintln!("  This build would not be safe to point at a repository.");
    anstream::eprintln!("  Nothing was read and nothing was run.");
    anstream::eprintln!();
    Some(ExitCode::from(2))
}
