//! Checks the guard, parses arguments, dispatches. The work lives in
//! `deplyd-core`, which cannot print.

mod cli;
mod completions;
mod init;
mod render;
mod stub;
mod term;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use anstream::println;
use clap::Parser;

use deplyd_core::context::{Context, ContextError};
use deplyd_core::gateway::credential;
use deplyd_core::gateway::http::ReadOnlyHttp;
use deplyd_core::gateway::selfcheck;
use deplyd_core::gateway::version::{Probe, ReadOnlyProbe};
use deplyd_core::github::GitHub;
use deplyd_core::repo::Repo;
use deplyd_core::settings::{Settings, settings_path};
use deplyd_core::targets::{self, ServerCommit, TargetSet};
use deplyd_core::verdict;

use cli::{Change, Cli, Command, ConfigAction, HookAction, ListWhat, StartupAction, WatchAction};
use render::Output;
use term::WebBase;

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
        Err(error) => return misread(error),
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
        render::before_leaving(move || {
            // Read again rather than kept: what is on disk by now is what
            // other processes have been told, and it is that copy being closed.
            if let Ok(mut record) = deplyd_core::watchers::find(&id) {
                record.mark_stopped();
            }
        });
    }
    let output = Output { json: options.json };

    match &command {
        Command::Check => {
            show_self_check();
            return ExitCode::SUCCESS;
        }
        Command::Quota => {
            return show_quota();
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
            return run_at_startup(id.as_deref());
        }
        Command::Watch {
            action: Some(WatchAction::Start { id }),
            ..
        } => {
            run_boot_entry(id.as_deref());
            return ExitCode::SUCCESS;
        }
        Command::Uninstall => {
            show_uninstall();
            return ExitCode::SUCCESS;
        }
        Command::Update => {
            show_update();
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
        watchers(action);
        return ExitCode::SUCCESS;
    }

    if let Command::List {
        what: ListWhat::Watchers,
        ..
    } = &command
    {
        // Housekeeping first, so what the list counts as hidden is
        // what is actually still there.
        deplyd_core::watchers::tidy();
        render::watchers(&deplyd_core::watchers::all(), &deplyd_core::startup::all());
        return ExitCode::SUCCESS;
    }

    let mut settings = match Settings::read(&settings_path()) {
        Ok(settings) => settings,
        Err(why) => render::stop(&why, &["Fix or remove the file, then try again.".into()]),
    };

    if let Command::Hooks { action } = &command {
        hooks(&mut settings, action);
        return ExitCode::SUCCESS;
    }

    if let Command::Remember { what, value } = &command {
        remember(&mut settings, what.as_deref(), value.as_deref());
        return ExitCode::SUCCESS;
    }

    if let Command::List {
        what: ListWhat::Hooks,
        ..
    } = &command
    {
        render::hooks(&settings.hooks);
        return ExitCode::SUCCESS;
    }

    let repo = open_repo(&options.repo_path, &settings);

    if matches!(
        command,
        Command::List {
            what: ListWhat::Authors,
            ..
        }
    ) {
        render::authors(&repo);
        return ExitCode::SUCCESS;
    }

    // Before the author is resolved: a tab press must not error on a missing name.
    if let Command::Complete { what, .. } = &command {
        complete(&repo, &settings, what.as_deref());
        return ExitCode::SUCCESS;
    }

    let author = author_for(&command, &options, &settings, &repo);

    // The flag beats the kept default beats the built-in.
    let depth = options
        .depth
        .or(settings.depth)
        .map(|value| value as usize)
        .unwrap_or(deplyd_core::report::DEFAULT_DEPTH);
    let take = options.take.or(settings.take).unwrap_or(cli::DEFAULT_TAKE);
    let skip = options.skip.or(settings.skip).unwrap_or(0);

    let mut context = match Context::build(repo.root(), author.clone(), settings.clone()) {
        Ok(context) => context,
        Err(error) => build_from_deployments(&repo, author, settings, error),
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
        render::environments(&context);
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
        init::run(&context, &repo, options.force);
        return ExitCode::SUCCESS;
    }

    if let Err(error) = context.select_environment(options.environment.as_deref().unwrap_or("")) {
        stop_for_context(&error);
    }

    if matches!(command, Command::Config { action: None, .. }) {
        render::config(&context);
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
        } => Some(read_run_id(id.as_ref())),
        _ => None,
    };
    let asked = match &command {
        Command::Status {
            change: Some(Change::Run { .. }),
            ..
        } => None,
        Command::Status { change, .. } => change.as_ref().map(|change| Asked::read(change, verb)),
        Command::Watch { action, .. } => action
            .as_ref()
            .and_then(WatchAction::change)
            .map(|change| Asked::read(&change, verb)),
        _ => None,
    };

    // Read here, with the other arguments and before any request: a typo in a
    // duration is the user's to fix, and finding out after a round trip is worse.
    let watch_plan = match &command {
        Command::Watch {
            duration, every, ..
        } => Some(WatchPlan::read(
            asked.clone(),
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
    ) = (cli::should_detach(&command), &command, &watch_plan)
    {
        // Registered first: a watch that cannot be written into the startup
        // folder should say so before one runs that will not come back.
        let mut startup_id = startup_id.clone().unwrap_or_default();
        if *at_login || *at_boot {
            match register_at_start(&repo, *at_boot) {
                Ok(id) => startup_id = id,
                Err(why) => render::stop(&why, &["Nothing was started.".into()]),
            }
        }
        return start_in_background(&context, &repo, plan, startup_id);
    }

    let (github, slug, web) = open_github(&repo);
    let mut cache = deplyd_core::cache::Cache::open(&slug.0, &slug.1);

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
        return list_runs(&context, &repo, &github, &output);
    }

    if let Some(run_id) = run_id {
        return report_run(&context, &repo, &github, &mut cache, &web, &output, run_id);
    }

    // Both made before the first look, which can itself be refused and waited
    // out: a deadline created afterwards would not count that wait.
    let running_as = match &command {
        Command::Watch { watcher_id, .. } => watcher_id.clone(),
        _ => None,
    };
    let mut record = running_as
        .as_deref()
        .and_then(|id| deplyd_core::watchers::find(id).ok());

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
        && wait_until_replaced_watcher_stops(replaces, watcher)
    {
        return finished(record.as_mut(), options.json, "asked to stop", no_answer);
    }
    // What the replaced watcher did not see is announced rather than absorbed.
    let announce_after = replaces
        .as_deref()
        .and_then(|replaced| deplyd_core::watchers::find(replaced).ok())
        .and_then(|old| old.announce_runs_after(deplyd_core::watchers::now()));
    let deadline = watch_plan
        .as_ref()
        .and_then(|plan| plan.length)
        .map(|length| Instant::now() + length);

    // Retried rather than abandoned when a watcher is doing the looking. A
    // refused request answers empty, and "no targets, nothing live" reads as a
    // fact about the repository when it is not - while exiting here would kill a
    // watcher that started at boot into a spent allowance.
    let (runs, mut targets, looked_at) = loop {
        let looked_at = deplyd_core::watchers::now();
        let runs = collect_runs(&context, &github, &output);
        let targets = targets::build(&context, &repo, &github, &runs, &mut cache, |line| {
            output.note(line)
        });
        cache.save();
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
            stop_for_spent_allowance(wait);
        }

        // The same floor the loop uses: without it a reset almost due gives a
        // one second wait, and this becomes a tight retry against the refusal.
        let wait = wait.max(Duration::from_secs(60));
        if !options.json {
            render::watch_paused(wait);
        }
        // Measured against the deadline the whole watch shares, so waiting out
        // a refusal spends the time it was given rather than adding to it.
        if let Some(reason) = wait_without_going_quiet(wait, &mut record, deadline) {
            return finished(record.as_mut(), options.json, reason, no_answer);
        }
        github.forget();
    };

    if targets.targets.is_empty() {
        stop_for_no_targets(&context, &targets, runs.len());
    }

    // Worked out before anything prints, because the JSON path needs it too.
    let labels: Vec<String> = targets.targets.iter().map(|t| t.label.clone()).collect();
    for index in 0..targets.targets.len() {
        let concerns = targets::concerns_for(&targets.targets[index], &runs, &labels, &github);
        targets.targets[index].concerns = concerns;
    }
    let probe = open_probe();
    deplyd_core::version::ask_servers(&context, probe.as_ref(), &mut targets);

    if let Some(plan) = watch_plan {
        return watch_loop(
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

    match asked {
        Some(change) => {
            let mut report = match &change {
                Asked::Commit(reference) => {
                    let report = verdict::commit_report(&context, &repo, &targets, reference);
                    if report.status == verdict::Status::NotFound {
                        render::stop(
                            &format!("No such commit in this clone: {reference}"),
                            &[
                                "deplyd reads history from your own clone, so it has to be there."
                                    .into(),
                                "Fetch, then run this again.".into(),
                            ],
                        );
                    }
                    report
                }
                Asked::PullRequest(number) => {
                    verdict::pull_request_report(&context, &repo, &github, &targets, *number)
                }
            };
            mark_rolled_back_targets(
                &context,
                &repo,
                &github,
                &mut cache,
                &output,
                (&runs, &targets),
                &mut report,
            );

            if options.json {
                let document = verdict::PullRequestJson {
                    change: report.clone(),
                    targets: verdict::target_reports(&context, &targets),
                };
                print_json(&document);
            } else {
                render::target_summary(&context, &targets, &repo, &web, None);
                render::change(&targets, &report, &web);
            }

            ExitCode::from(verdict::exit_code(report.status, report.uncertain))
        }
        None => {
            // The pending list compares against the default branch, so it needs a
            // fetch. Only say so when one actually happened.
            if matches!(repo.fetch_once(), Ok(true)) {
                output.note("  fetching: so the pending list is current...");
            }

            // JSON lists every change, not a page, so it groups them all.
            let take = if options.json {
                usize::MAX
            } else {
                take as usize
            };
            let mut report = match deplyd_core::report::status(
                &repo,
                &targets.targets,
                context.author.as_deref(),
                take,
                skip as usize,
                depth,
            ) {
                Ok(report) => report,
                Err(error) => render::stop(&error.to_string(), &[]),
            };
            let sync_branches = context.sync_branches();
            let group = context.group_merged_commits();
            if group {
                report.group_merged_pull_requests(
                    &repo,
                    &targets.targets,
                    sync_branches,
                    &github,
                    &mut cache,
                );
            }
            report.hide_sync_pull_requests(sync_branches, &github, &mut cache);

            if options.json {
                let document = verdict::StatusJson {
                    author: report.author.clone(),
                    environment: context.environment.clone(),
                    targets: verdict::target_reports(&context, &targets),
                    changes: report
                        .live
                        .iter()
                        .map(|entry| verdict::ChangeReport {
                            label: entry.label.clone(),
                            author: entry.author.clone(),
                            id: entry.id.clone(),
                            title: entry.title.clone(),
                            commit: entry.sha.clone(),
                            url: change_url(&web, entry),
                            reverted: deplyd_core::history::was_reverted(
                                &entry.sha,
                                &report.reverted,
                            ),
                        })
                        .collect(),
                };
                print_json(&document);
            } else {
                let lists = targets
                    .targets
                    .iter()
                    .map(|target| {
                        let mut pending =
                            deplyd_core::report::pending(&repo, target, context.author.as_deref())?;
                        if group {
                            pending = deplyd_core::report::group_pending(
                                pending,
                                &repo,
                                target,
                                sync_branches,
                                &github,
                                &mut cache,
                            );
                        }
                        Some(deplyd_core::report::hide_sync_pull_requests(
                            pending,
                            sync_branches,
                            &github,
                            &mut cache,
                        ))
                    })
                    .collect();
                let pending = render::Pending {
                    lists,
                    page: render::Page {
                        take: take as usize,
                        skip: skip as usize,
                    },
                };
                render::target_summary(&context, &targets, &repo, &web, Some(&pending));
                render::status(&context, &targets, &report, &web, depth);
            }

            ExitCode::SUCCESS
        }
    }
}

/// A command line that could not be read. clap answers a typo with a usage
/// block and a missing subcommand with the whole help page, so this says what
/// was not understood and leaves the rest to `--help`.
fn misread(error: clap::Error) -> ExitCode {
    use clap::error::{ContextKind, ContextValue, ErrorKind};

    // --help and --version are not mistakes: they are the output.
    if matches!(
        error.kind(),
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
    ) {
        let _ = error.print();
        if error.kind() == ErrorKind::DisplayHelp {
            show_reading_key(help_subject().as_deref());
        }
        return ExitCode::SUCCESS;
    }

    let one = |kind| match error.get(kind) {
        Some(ContextValue::String(value)) => Some(value.clone()),
        _ => None,
    };
    let many = |kind| match error.get(kind) {
        Some(ContextValue::Strings(values)) => values.clone(),
        _ => Vec::new(),
    };

    let mut hints: Vec<String> = Vec::new();
    // Which verb the mistake was under, so --help can point at that one.
    let mut verb = "deplyd".to_string();

    let said = match error.kind() {
        ErrorKind::InvalidSubcommand => {
            let what = one(ContextKind::InvalidSubcommand).unwrap_or_else(|| "that".into());
            for near in many(ContextKind::SuggestedSubcommand) {
                hints.push(format!("Did you mean {}?", near.trim_matches('\'')));
            }
            format!("deplyd has no '{what}' command.")
        }
        ErrorKind::UnknownArgument => {
            let what = one(ContextKind::InvalidArg).unwrap_or_else(|| "that".into());
            for near in many(ContextKind::SuggestedArg) {
                hints.push(format!("Did you mean {}?", near.trim_matches('\'')));
            }
            format!("'{what}' is not one of this command's options.")
        }
        ErrorKind::MissingSubcommand => {
            // clap names the path as it was invoked, e.g. "deplyd.exe list".
            let path = one(ContextKind::InvalidSubcommand).unwrap_or_default();
            let mut words = path.split_whitespace().skip(1).peekable();
            let nested = words.peek().is_some();

            // Asked of the tree, not the error: clap's list counts `complete`,
            // which is hidden because the shell calls it and people do not.
            let choices = visible_children(words);
            if !choices.is_empty() {
                hints.push(choices.join(", "));
            }

            if nested {
                verb = path.replace(".exe", "");
                format!("{verb} needs to know which one.")
            } else {
                "deplyd needs to know what to do.".to_string()
            }
        }
        // Everything else is about a value, and clap's own first line already
        // names it better than a guess from the kind would.
        _ => summary(&error),
    };

    hints.push(format!("Run {verb} --help to see what it takes."));
    render::refuse(&said, &hints);
    // 2 is what a shell expects of a usage error, and is not one of the verdicts.
    ExitCode::from(2)
}

/// clap's own first line, without its "error: " prefix or the usage block under it.
fn summary(error: &clap::Error) -> String {
    let rendered = error.render().to_string();
    let first = rendered
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_default();
    first
        .trim()
        .strip_prefix("error: ")
        .unwrap_or(first.trim())
        .to_string()
}

fn print_json<T: serde::Serialize>(document: &T) {
    match serde_json::to_string_pretty(document) {
        Ok(text) => println!("{text}"),
        Err(error) => render::stop(&format!("could not write JSON: {error}"), &[]),
    }
}

fn refuse_if_guard_is_broken() -> Option<ExitCode> {
    let failures = selfcheck::failures();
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

fn open_repo(requested: &Option<String>, settings: &Settings) -> Repo {
    let path: PathBuf = requested
        .clone()
        .or_else(|| settings.repo_path.clone())
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    match Repo::discover(&path) {
        Ok(repo) => repo,
        Err(_) => render::stop(
            &format!("Not a git repository: {}", path.display()),
            &[
                "Either cd into a repo first, or point at one:".into(),
                "deplyd --repo-path <path to a repo>".into(),
                "deplyd remember repo <path to a repo>".into(),
            ],
        ),
    }
}

/// The author a command filters on. Only status and watch filter, so only they
/// stop without one; config shows the one it would use.
fn author_for(
    command: &Command,
    options: &cli::Options,
    settings: &Settings,
    repo: &Repo,
) -> Option<String> {
    if options.anyone {
        return None;
    }
    match command {
        Command::Status {
            change: Some(Change::Run { .. } | Change::Pr { .. } | Change::Commit { .. }),
            ..
        } => None,
        Command::Status { .. } | Command::Watch { .. } => {
            Some(resolve_author(&options.author, settings, repo))
        }
        Command::Config { action: None, .. } => find_author(&options.author, settings, repo),
        _ => None,
    }
}

fn find_author(requested: &Option<String>, settings: &Settings, repo: &Repo) -> Option<String> {
    if let Some(author) = requested.clone().filter(|a| !a.trim().is_empty()) {
        return Some(author);
    }
    if let Some(author) = settings.author.clone().filter(|a| !a.trim().is_empty()) {
        return Some(author);
    }
    repo.config("user.name")
}

fn resolve_author(requested: &Option<String>, settings: &Settings, repo: &Repo) -> String {
    if let Some(author) = find_author(requested, settings, repo) {
        return author;
    }

    // git log --author='' matches everyone, reporting their work as yours.
    render::stop(
        "No author to filter on.",
        &[
            "Pass one with -A <name>, or keep one with: deplyd remember author <name>".into(),
            "It normally comes from git config user.name, which is not set here.".into(),
        ],
    )
}

/// A repository with no deploy workflow may still deploy, through Vercel for
/// one, which GitHub records as deployments. Asked only once the workflows have
/// nothing to say, so other repositories spend no request on it.
fn build_from_deployments(
    repo: &Repo,
    author: Option<String>,
    settings: Settings,
    error: ContextError,
) -> Context {
    let no_deploy_workflow = matches!(
        error,
        ContextError::NoWorkflowDirectory(_) | ContextError::NoDeployWorkflows { .. }
    );
    // Without a GitHub origin there are no deployments to ask about either.
    let on_github = repo
        .config("remote.origin.url")
        .is_some_and(|url| credential::parse_remote(&url).is_some());
    if !no_deploy_workflow || !on_github {
        stop_for_context(&error);
    }

    let (github, _, _) = open_github(repo);
    let found = github.deployment_environments();
    if found.is_empty() {
        stop_for_context(&error);
    }
    match Context::build_with_deployments(repo.root(), author, settings, found) {
        Ok(context) => context,
        Err(error) => stop_for_context(&error),
    }
}

fn open_github(repo: &Repo) -> (GitHub, (String, String), WebBase) {
    let Some(url) = repo.config("remote.origin.url") else {
        render::stop(
            "This repository has no origin remote, so there is nothing on GitHub to read.",
            &["deplyd reads runs and deployments for the repo origin points at.".into()],
        )
    };

    let web = WebBase(credential::web_base(&url).unwrap_or_default());
    let Some((owner, name)) = credential::parse_remote(&url) else {
        render::stop(
            &format!("Could not read an owner and repository out of: {url}"),
            &["deplyd expects an origin pointing at a GitHub repository.".into()],
        )
    };

    // A stubbed GitHub, when one is configured: nothing to authenticate against.
    if let Some(files) = stub::FileTransport::from_environment() {
        return (
            GitHub::new(Box::new(files), owner.clone(), name.clone()),
            (owner, name),
            web,
        );
    }

    let found = match credential::find() {
        Ok(found) => found,
        Err(error) => render::stop(
            &error.to_string(),
            &[gh_install_hint().into(), "gh auth login".into()],
        ),
    };

    match ReadOnlyHttp::new(found.token, GITHUB_API.to_string()) {
        Ok(http) => (
            GitHub::new(Box::new(http), owner.clone(), name.clone()),
            (owner, name),
            web,
        ),
        Err(error) => render::stop(&error.to_string(), &[]),
    }
}

/// Where version endpoints are asked: files when GitHub is stubbed, the network
/// otherwise.
fn open_probe() -> Box<dyn Probe> {
    if let Some(files) = stub::FileProbe::from_environment() {
        return Box::new(files);
    }
    match ReadOnlyProbe::new() {
        Ok(probe) => Box::new(probe),
        Err(error) => render::stop(&error, &[]),
    }
}

/// The one change a command was pointed at. `status` reports on it, `watch`
/// waits for it; being a subcommand, it cannot be both at once.
#[derive(Clone)]
enum Asked {
    PullRequest(u32),
    Commit(String),
}

impl Asked {
    /// `verb` spells the example back the way it was typed: `status pr`, `watch pr`.
    fn read(change: &Change, verb: &str) -> Self {
        match change {
            Change::Pr { number } => match cli::read_pull_request_number(number.as_ref()) {
                Ok(number) => Asked::PullRequest(number),
                Err(message) => render::stop(&message, &[format!("deplyd {verb} 412")]),
            },
            Change::Commit { reference } => match reference.as_deref().map(str::trim) {
                Some(text) if !text.is_empty() => Asked::Commit(text.to_string()),
                _ => render::stop(
                    "Which commit?",
                    &[
                        format!("deplyd {verb} a1b2c3d"),
                        "Anything git accepts works: a sha, a branch, a tag, HEAD.".into(),
                    ],
                ),
            },
            Change::Run { .. } => unreachable!("a run is read by read_run_id"),
        }
    }
}

fn read_run_id(id: Option<&String>) -> u64 {
    match cli::read_run_id(id) {
        Ok(id) => id,
        Err(message) => render::stop(
            &message,
            &[
                "deplyd status run 12345678901".into(),
                "The ID is in the run's URL, after /actions/runs/. The URL works too.".into(),
            ],
        ),
    }
}

/// Notes, for each target without the change, if the deploy before it had it.
fn mark_rolled_back_targets(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    cache: &mut deplyd_core::cache::Cache,
    output: &Output,
    (runs, targets): (&[deplyd_core::github::Run], &TargetSet),
    report: &mut verdict::PullRequestReport,
) {
    let note = |line: &str| output.note(line);
    // Targets deployed by the same run share what came before it.
    let mut earlier_by_position: std::collections::HashMap<usize, TargetSet> =
        std::collections::HashMap::new();
    for entry in &mut report.targets {
        if entry.status != verdict::TargetStatus::NotDeplyd {
            continue;
        }
        let Some(target) = targets.get(&entry.label) else {
            continue;
        };
        let Some(position) = runs.iter().position(|run| run.id == target.run_id) else {
            continue;
        };
        let earlier = earlier_by_position.entry(position).or_insert_with(|| {
            targets::build(context, repo, github, &runs[position + 1..], cache, note)
        });
        let Some(previous) = earlier.get(&entry.label) else {
            continue;
        };
        if !repo.is_ancestor(&report.commit, &previous.sha) {
            continue;
        }
        entry.was_live = Some(verdict::WasLiveReport {
            run_id: previous.run_id,
            run_url: previous.run_url.clone(),
            commit: previous.sha.clone(),
            deployed_at: previous.deployed_at.clone(),
        });
    }
    cache.save();
    if let Some(wait) = github.rate_limited() {
        stop_for_spent_allowance(wait);
    }
}

fn list_runs(context: &Context, repo: &Repo, github: &GitHub, output: &Output) -> ExitCode {
    let runs = collect_runs(context, github, output);
    if let Some(wait) = github.rate_limited() {
        stop_for_spent_allowance(wait);
    }
    render::runs(context, &runs, repo);
    ExitCode::SUCCESS
}

fn report_run(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    cache: &mut deplyd_core::cache::Cache,
    web: &WebBase,
    output: &Output,
    run_id: u64,
) -> ExitCode {
    let runs = collect_runs(context, github, output);
    if let Some(wait) = github.rate_limited() {
        stop_for_spent_allowance(wait);
    }

    let Some(position) = runs.iter().position(|run| run.id == run_id) else {
        let message = format!(
            "Run {run_id} is not among the recent {}deploys.",
            context.environment_phrase()
        );
        let reach = format!(
            "deplyd reads the last {} runs of each deploy workflow.",
            context.look_back
        );
        render::stop(
            &message,
            &[
                reach,
                "If it deployed another environment, name it with -E.".into(),
                "If it is older, read further back with --look-back or lookBack in .deplyd.json."
                    .into(),
            ],
        );
    };
    let run = &runs[position];
    if !run.succeeded() {
        let message =
            format!("Run {run_id} did not succeed, so deplyd does not read it as a deploy.");
        render::stop(&message, &[]);
    }

    if matches!(repo.fetch_once(), Ok(true)) {
        output.note("  fetching: so the commits in the run are here...");
    }
    let note = |line: &str| output.note(line);
    let (deployed, earlier, lists) =
        changes_of_run(context, repo, github, cache, &runs, position, note);
    if let Some(wait) = github.rate_limited() {
        stop_for_spent_allowance(wait);
    }
    if deployed.targets.is_empty() {
        let message = format!("Run {run_id} deployed no target deplyd recognises.");
        render::stop(&message, &["deplyd config shows which jobs count.".into()]);
    }

    if !output.json {
        render::run(context, run, &deployed, &earlier, &lists, repo, web);
        return ExitCode::SUCCESS;
    }

    let targets_json = run_targets_json(repo, web, &deployed, &earlier, &lists);
    print_json(&verdict::RunJson {
        run_id,
        environment: context.environment.clone(),
        targets: targets_json,
    });
    ExitCode::SUCCESS
}

/// What one run brought to each target it deployed: the changes since that
/// target's deploy before it. A list is None where there is no deploy before it
/// among `runs`.
fn changes_of_run(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    cache: &mut deplyd_core::cache::Cache,
    runs: &[deplyd_core::github::Run],
    position: usize,
    note: impl Fn(&str),
) -> (
    TargetSet,
    TargetSet,
    Vec<Option<Vec<deplyd_core::report::Entry>>>,
) {
    // The run itself, then the runs before it for what each target ran until then.
    let run = &runs[position];
    let deployed = targets::build(
        context,
        repo,
        github,
        std::slice::from_ref(run),
        cache,
        &note,
    );
    let earlier = targets::build(context, repo, github, &runs[position + 1..], cache, &note);
    cache.save();

    let sync_branches = context.sync_branches();
    let mut lists: Vec<Option<Vec<deplyd_core::report::Entry>>> = Vec::new();
    for target in &deployed.targets {
        let Some(previous) = earlier.get(&target.label) else {
            lists.push(None);
            continue;
        };
        let mut entries = deplyd_core::report::deployed_since(repo, &previous.sha, target);
        if context.group_merged_commits() {
            entries = deplyd_core::report::group_deployed(
                entries,
                repo,
                &previous.sha,
                target,
                sync_branches,
                github,
                cache,
            );
        }
        let entries =
            deplyd_core::report::hide_sync_pull_requests(entries, sync_branches, github, cache);
        lists.push(Some(entries));
    }
    (deployed, earlier, lists)
}

/// Turns what a run brought into the shape `status run --json` and hooks share.
fn run_targets_json(
    repo: &Repo,
    web: &WebBase,
    deployed: &TargetSet,
    earlier: &TargetSet,
    lists: &[Option<Vec<deplyd_core::report::Entry>>],
) -> Vec<verdict::RunTargetJson> {
    let mut targets_json = Vec::new();
    for (target, list) in deployed.targets.iter().zip(lists) {
        let previous = earlier.get(&target.label);
        let reverted = deplyd_core::history::reverted_commits(repo, &target.sha);
        let changes = list.as_ref().map(|entries| {
            entries
                .iter()
                .map(|entry| verdict::ChangeReport {
                    label: entry.label.clone(),
                    author: entry.author.clone(),
                    id: entry.id.clone(),
                    title: entry.title.clone(),
                    commit: entry.sha.clone(),
                    url: change_url(web, entry),
                    reverted: deplyd_core::history::was_reverted(&entry.sha, &reverted),
                })
                .collect()
        });
        targets_json.push(verdict::RunTargetJson {
            label: target.label.clone(),
            commit: target.sha.clone(),
            previous_commit: previous.map(|previous| previous.sha.clone()),
            previous_run_id: previous.map(|previous| previous.run_id),
            changes,
        });
    }
    targets_json
}

/// The pull request a change came in with, or its commit when there is none.
fn change_url(web: &WebBase, entry: &deplyd_core::report::Entry) -> String {
    match entry.pull_request {
        Some(number) => web.pull_request(number),
        None => web.commit(&entry.sha),
    }
}

/// Looking oftener than this spends an hourly allowance fast for very little:
/// a look costs a request per deploy workflow, plus a few for what it finds.
const FASTEST_LOOK: Duration = Duration::from_secs(10);

/// Everything `watch` was asked for, checked before anything is fetched.
struct WatchPlan {
    until: Option<Asked>,
    every: Duration,
    length: Option<Duration>,
}

impl WatchPlan {
    fn read(
        until: Option<Asked>,
        duration: Option<&str>,
        every: Option<&str>,
        kept: Option<u32>,
    ) -> Self {
        let interval = read_interval(every, kept.unwrap_or(60) as u64, "--every");
        if interval < FASTEST_LOOK {
            render::stop(
                &format!(
                    "Looking every {}s is faster than deplyd will go.",
                    interval.as_secs()
                ),
                &[
                    format!(
                        "{}s is the floor: a look costs several requests, out of an hourly allowance.",
                        FASTEST_LOOK.as_secs()
                    ),
                    "--every 5m is plenty for watching a deploy you are waiting on.".into(),
                ],
            );
        }

        Self {
            until,
            every: interval,
            length: duration.map(|given| read_interval(Some(given), 0, "--for")),
        }
    }
}

fn read_interval(text: Option<&str>, fallback: u64, flag: &str) -> Duration {
    match text {
        None => Duration::from_secs(fallback),
        Some(given) => match deplyd_core::watch::parse_duration(given) {
            // Too long to add to the clock is too long to wait.
            Some(duration) if Instant::now().checked_add(duration).is_some() => duration,
            _ => render::stop(
                &format!("'{given}' is not a length of time."),
                &[format!("{flag} 30s, {flag} 5m and {flag} 2h all work.")],
            ),
        },
    }
}

/// Polls, says what changed, and stops when it was told to. The first look is
/// the baseline: announcing everything already true would be a wall of news.
#[allow(clippy::too_many_arguments)]
fn watch_loop(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    probe: &dyn Probe,
    cache: &mut deplyd_core::cache::Cache,
    web: &WebBase,
    options: &cli::Options,
    depth: usize,
    first: (Vec<deplyd_core::github::Run>, TargetSet, i64),
    plan: WatchPlan,
    // Set when this is the detached copy, so it can stamp its own record and
    // notice when it has been asked to stop.
    mut record: Option<deplyd_core::watchers::Watcher>,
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
    let mut previous: Option<deplyd_core::watch::Snapshot> = None;
    let (mut runs, mut targets, mut looked_at) = first;
    let mut hooks = context.settings.hooks.clone();
    let mut settings_unread: Option<String> = None;

    if !options.json {
        render::watch_opening(context, until.as_ref(), every, deadline.is_some());
    }

    // The first look needs one too. A stale clone has never heard of what went
    // live overnight, so the baseline reads empty and the next look, the fetched
    // one, announces the lot.
    let _ = repo.fetch_again();

    loop {
        let mut report = match deplyd_core::report::status(
            repo,
            &targets.targets,
            context.author.as_deref(),
            usize::MAX,
            0,
            depth,
        ) {
            Ok(report) => report,
            Err(error) => render::stop(&error.to_string(), &[]),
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
                render::watch_paused(wait);
            }
            if let Some(reason) = wait_without_going_quiet(wait, &mut record, deadline) {
                let code = match until {
                    Some(_) => ExitCode::from(2),
                    None => ExitCode::SUCCESS,
                };
                return finished(record.as_mut(), options.json, reason, code);
            }
            github.forget();
            let _ = repo.fetch_again();
            looked_at = deplyd_core::watchers::now();
            runs = collect_runs(context, github, &quiet);
            targets = targets::build(context, repo, github, &runs, cache, |_| {});
            deplyd_core::version::ask_servers(context, probe, &mut targets);
            cache.save();
            continue;
        }

        let snapshot = snapshot_of(&runs, &targets, &report);
        // A look that could not read is neither news nor a baseline.
        let whole = look_was_whole(github, repo);
        if whole && let Some(since) = announce_after.take() {
            previous = Some(deplyd_core::watch::baseline_before(&snapshot, since));
        }
        if whole && let Some(before) = &previous {
            // Read every look, so hooks added or removed since the watcher
            // started count too.
            reread_hooks(&mut hooks, &mut settings_unread);
            for mut event in deplyd_core::watch::changes(before, &snapshot, &context.environment) {
                let wanted = options.json || !hooks.is_empty();
                if wanted && event.kind == deplyd_core::watch::Kind::DeploySucceeded {
                    event.targets =
                        what_run_brought(context, repo, github, cache, web, &runs, &event);
                }
                render::watch_event(&event, options.json, web);
                kick_hooks(&hooks, &event, &mut record, options.json);
            }
        }
        if whole {
            previous = Some(deplyd_core::watch::remember(previous.take(), snapshot));
        }
        if whole && let Some(watcher) = record.as_mut() {
            watcher.last_look = Some(looked_at);
        }

        // Stamped every look, and the same look picks up whatever another
        // process wrote - which is how being asked to stop arrives.
        if let Some(watcher) = record.as_mut()
            && watcher.beat()
        {
            let code = watch_exit_code(context, repo, github, &targets, until.as_ref());
            return finished(record.as_mut(), options.json, "asked to stop", code);
        }

        // Asked after the events, so the run that carried a change is reported
        // before the watcher exits on it.
        if let Some((code, reason)) = watch_reached(context, repo, github, &targets, until.as_ref())
        {
            if !options.json {
                render::watch_closing(reason);
            }
            if let Some(watcher) = record.as_mut() {
                watcher.mark_stopped();
            }
            return code;
        }
        let out_of_time = || deadline.is_some_and(|end| Instant::now() >= end);
        if out_of_time() {
            let code = watch_exit_code(context, repo, github, &targets, until.as_ref());
            return finished(record.as_mut(), options.json, "time is up", code);
        }

        // Never sleep past the deadline: --for 30s with --every 5m should stop at
        // thirty seconds, not five minutes.
        let pause = match deadline {
            Some(end) => every.min(end.saturating_duration_since(Instant::now())),
            None => every,
        };
        std::thread::sleep(pause);

        // Checked again rather than falling into a look nobody will read.
        if out_of_time() {
            let code = watch_exit_code(context, repo, github, &targets, until.as_ref());
            return finished(record.as_mut(), options.json, "time is up", code);
        }

        // Everything memoised is from the last look, and a watcher that trusted
        // it would report nothing for as long as it ran.
        github.forget();
        let _ = repo.fetch_again();
        looked_at = deplyd_core::watchers::now();
        runs = collect_runs(context, github, &quiet);
        targets = targets::build(context, repo, github, &runs, cache, |_| {});
        deplyd_core::version::ask_servers(context, probe, &mut targets);
        cache.save();
    }
}

/// What a run the watcher saw succeed brought, for its event. None when it cannot
/// be told whole: the allowance ran out, or the run deployed no known target.
fn what_run_brought(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    cache: &mut deplyd_core::cache::Cache,
    web: &WebBase,
    runs: &[deplyd_core::github::Run],
    event: &deplyd_core::watch::Event,
) -> Option<Vec<verdict::RunTargetJson>> {
    let run_id: u64 = event.id.parse().ok()?;
    let position = runs
        .iter()
        .position(|run| run.id == run_id && run.from_deployment == event.deployment)?;
    let (deployed, earlier, lists) =
        changes_of_run(context, repo, github, cache, runs, position, |_| {});
    // A refused look reads as nothing deployed. The next look pauses for it.
    if github.rate_limited().is_some() || deployed.targets.is_empty() {
        return None;
    }
    Some(run_targets_json(repo, web, &deployed, &earlier, &lists))
}

/// Waits, without going quiet.
///
/// A rate limit can pause a watcher for the best part of an hour, and a record
/// unstamped for three intervals reads as `Lost` - which `watchers stop` then
/// refuses as "not running". So the wait is taken in slices.
fn wait_without_going_quiet(
    wait: Duration,
    record: &mut Option<deplyd_core::watchers::Watcher>,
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
fn wait_until_replaced_watcher_stops(
    replaced: &str,
    watcher: &mut deplyd_core::watchers::Watcher,
) -> bool {
    let still_live = || deplyd_core::watchers::find(replaced).is_ok_and(|old| old.is_live());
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
fn finished(
    record: Option<&mut deplyd_core::watchers::Watcher>,
    json: bool,
    reason: &str,
    code: ExitCode,
) -> ExitCode {
    if !json {
        render::watch_closing(reason);
    }
    if let Some(watcher) = record {
        watcher.mark_stopped();
    }
    code
}

/// The code `status` gives for the change being waited for, or 0 when the watch
/// waits for nothing in particular.
fn watch_exit_code(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    targets: &TargetSet,
    until: Option<&Asked>,
) -> ExitCode {
    let Some(asked) = until else {
        return ExitCode::SUCCESS;
    };
    let report = report_for(context, repo, github, targets, asked);
    ExitCode::from(verdict::exit_code(report.status, report.uncertain))
}

fn report_for(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    targets: &TargetSet,
    asked: &Asked,
) -> verdict::PullRequestReport {
    match asked {
        Asked::PullRequest(number) => {
            verdict::pull_request_report(context, repo, github, targets, *number)
        }
        Asked::Commit(reference) => verdict::commit_report(context, repo, targets, reference),
    }
}

/// Whether the thing being waited for has happened, and what to say about it.
/// None means keep watching; saying it is the caller's job.
fn watch_reached(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    targets: &TargetSet,
    until: Option<&Asked>,
) -> Option<(ExitCode, &'static str)> {
    let report = report_for(context, repo, github, targets, until?);

    // A server still on the old commit is a restart in progress, so wait for it.
    let server_behind = report.targets.iter().any(|entry| {
        let server = targets
            .get(&entry.label)
            .and_then(|target| target.server.as_ref());
        matches!(server, Some(ServerCommit::Differs(_)))
    });

    match report.status {
        verdict::Status::Deplyd if server_behind => None,
        verdict::Status::Verified | verdict::Status::Deplyd => Some((
            ExitCode::from(verdict::exit_code(report.status, report.uncertain)),
            "what you were waiting for is live",
        )),
        // A pull request that cannot ever go live is not something to wait out.
        verdict::Status::NotFound | verdict::Status::NotCovered => Some((
            ExitCode::from(verdict::exit_code(report.status, report.uncertain)),
            "there is nothing here to wait for",
        )),
        _ => None,
    }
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
    report: &deplyd_core::report::Status,
) -> deplyd_core::watch::Snapshot {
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

    deplyd_core::watch::Snapshot {
        runs: runs
            .iter()
            .map(|run| {
                let key = deplyd_core::watch::RunKey {
                    deployment: run.from_deployment,
                    id: run.id,
                    attempt: run.run_attempt,
                };
                (
                    key,
                    deplyd_core::watch::RunState {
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
                    deplyd_core::watch::LiveChange {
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

fn collect_runs(
    context: &Context,
    github: &GitHub,
    output: &Output,
) -> Vec<deplyd_core::github::Run> {
    let facts: Vec<_> = context.environment_facts().collect();

    // One request per workflow, all at once: they are unrelated, and waiting for
    // each in turn was latency spent for nothing.
    let requests: Vec<deplyd_core::github::WorkflowRequest> = facts
        .iter()
        .enumerate()
        .map(|(index, fact)| deplyd_core::github::WorkflowRequest {
            index,
            file: fact.file.clone(),
            look_back: context.look_back,
        })
        .collect();

    let mut runs = Vec::new();
    for (index, found) in github.runs_for_workflows(&requests) {
        let fact = facts[index];
        if found.is_empty() {
            output.note(&format!("  no runs read for {}", fact.file));
        }
        for mut run in found {
            run.workflow_file = fact.file.clone();
            run.workflow_token = fact.token.clone();
            run.needs_log = fact.needs_log();
            runs.push(run);
        }
    }

    runs.sort_by(|a, b| b.started_at().cmp(a.started_at()));
    runs.dedup_by_key(|run| run.id);
    runs = narrow_to_environment(context, github, output, runs);

    // Deployments made outside Actions name their environment themselves, so they
    // join after the narrowing.
    for environment in context.deployments_for_environment() {
        runs.extend(github.deployment_runs(&environment));
    }
    runs.sort_by(|a, b| b.started_at().cmp(a.started_at()));
    runs
}

/// The runs that deployed the chosen environment, when the workflows alone do not
/// say.
fn narrow_to_environment(
    context: &Context,
    github: &GitHub,
    output: &Output,
    runs: Vec<deplyd_core::github::Run>,
) -> Vec<deplyd_core::github::Run> {
    // The API does not expose dispatch inputs, but it does record a deployment per
    // environment linking back to the run that created it.
    if !runs.is_empty() && !context.environment.is_empty() && !context.narrowed_by_name {
        // GitHub files deployments under the declared names, like `prod`.
        let mut names = context.declared_environment_names();
        if names.is_empty() {
            names.push(context.environment.clone());
        }
        let matching: Vec<u64> = names
            .iter()
            .flat_map(|name| github.deployments(name))
            .collect();
        if matching.is_empty() {
            output.note(&format!(
                "  no deployment records for '{}'; showing runs from every environment",
                context.environment
            ));
        } else {
            let filtered: Vec<_> = runs
                .iter()
                .filter(|run| matching.contains(&run.id))
                .cloned()
                .collect();
            if filtered.is_empty() {
                output.note(&format!(
                    "  no runs matched the deployment records for '{}'; showing runs from every environment",
                    context.environment
                ));
            } else {
                output.note(&format!(
                    "  matched {} run(s) to '{}' via GitHub deployments",
                    filtered.len(),
                    context.environment
                ));
                return filtered;
            }
        }
    }

    runs
}

/// "Nothing found" is a dead end. An ignore word matching by accident is the usual
/// cause, so name the jobs that were passed over.
fn stop_for_no_targets(context: &Context, targets: &TargetSet, runs: usize) -> ! {
    // Nothing succeeded is a different answer from nothing was recognised, and
    // saying the second when the first is true sends people looking at job names.
    if targets.runs_available == 0 {
        let phrase = context.environment_phrase();
        if runs == 0 {
            render::stop(
                &format!("No {phrase}deploy runs found."),
                &[
                    "The workflows deplyd found have never run, or the runs are older than it looks back."
                        .into(),
                    "Run deplyd config to see which workflows it is looking at.".into(),
                ],
            );
        }
        render::stop(
            &format!("No successful {phrase}deploy runs found."),
            &[
                format!("{runs} run(s) were found, and none of them succeeded."),
                "deplyd reports what was deployed, so it has nothing to report yet.".into(),
            ],
        );
    }

    let mut hints = vec![
        format!(
            "Looked at the newest {} runs of each workflow, stopping after {} in a row revealed no new target.",
            context.look_back,
            targets::BARREN_RUNS_BEFORE_STOPPING
        ),
        "A target deployed less recently than that will not be found.".into(),
        "--look-back or lookBack in .deplyd.json reads further back.".into(),
    ];

    if !targets.ignored_jobs.is_empty() {
        hints.push("These jobs were skipped:".into());
        for (name, why) in &targets.ignored_jobs {
            hints.push(format!("  {name} - {why}"));
        }
        hints.push("Set ignoreJobs in .deplyd.json to change that list.".into());
    }

    render::stop(
        &format!(
            "No deploy jobs recognised in the recent {}runs.",
            context.environment_phrase()
        ),
        &hints,
    )
}

fn stop_for_context(error: &ContextError) -> ! {
    match error {
        ContextError::NoWorkflowDirectory(path) => render::stop(
            &format!("No .github/workflows found in {}", path.display()),
            &["There is nothing for deplyd to inspect in this repository.".into()],
        ),
        ContextError::NoDeployWorkflows { pattern, .. } => render::stop(
            "No deploy workflows found.",
            &[
                format!(
                    "Workflow names were searched for /{pattern}/, and no job declares an environment."
                ),
                "Add .deplyd.json at the repo root with a deployPattern or an explicit environments map.".into(),
                "See the README section \"Adapting it to your repo\".".into(),
            ],
        ),
        ContextError::UnreadableOverride { path, reason } => render::stop(
            "Your deplyd settings file could not be read.",
            &[
                path.display().to_string(),
                reason.clone(),
                "Ignoring it would drop the corrections it exists to hold, so deplyd stops.".into(),
                "Fix the JSON, or delete the file to go back to what auto-configuration finds.".into(),
            ],
        ),
        ContextError::BadDeployPattern { pattern, reason } => render::stop(
            &format!("deployPattern /{pattern}/ is not a valid regex."),
            &[reason.clone(), "Correct it in .deplyd.json.".into()],
        ),
        ContextError::UnreadableWorkflow { file, error } => render::stop(
            &format!("Could not read {file}"),
            &[error.to_string()],
        ),
        ContextError::AmbiguousEnvironment { requested, matched } => render::stop(
            &format!("Ambiguous environment '{requested}'"),
            &[
                format!("It matches: {}", matched.join(", ")),
                "Spell out more of the name.".into(),
            ],
        ),
        ContextError::UnknownEnvironment {
            requested,
            detected,
            from_settings,
        } => {
            let mut hints = vec![
                format!("Detected: {}", detected.join(", ")),
                "Run deplyd list environments to see where each one came from.".into(),
            ];
            if *from_settings {
                // Nobody typed this, so say where it came from before they go looking.
                hints.push(
                    "This came from a remembered default. Change it with: deplyd remember environment <name>"
                        .into(),
                );
            }
            render::stop(&format!("Unknown environment '{requested}'"), &hints)
        }
    }
}

fn remember(settings: &mut Settings, what: Option<&str>, value: Option<&str>) {
    let usage = [
        "deplyd remember author \"Ada\"".to_string(),
        "deplyd remember environment staging".to_string(),
        "deplyd remember repo <path>".to_string(),
        "deplyd remember every 5m".to_string(),
        "deplyd remember depth 500".to_string(),
        "deplyd remember take 20".to_string(),
        "deplyd remember author reset".to_string(),
    ];

    let Some(key) = what.map(str::to_lowercase) else {
        render::stop("What should be remembered?", &usage);
    };
    let Some(value) = value.filter(|v| !v.trim().is_empty()) else {
        render::stop(
            &format!("Remember {key} as what?"),
            &[format!("deplyd remember {key} <value>")],
        );
    };

    let reset = value.trim() == "reset";
    match key.as_str() {
        "author" if reset => settings.author = None,
        "environment" if reset => settings.environment = None,
        "every" if reset => settings.watch_every = None,
        "depth" if reset => settings.depth = None,
        "take" if reset => settings.take = None,
        "skip" if reset => settings.skip = None,
        "repo" if reset => settings.repo_path = None,
        "author" => settings.author = Some(value.to_string()),
        "environment" => settings.environment = Some(value.to_string()),
        "every" => match deplyd_core::watch::parse_duration(value) {
            // Refused here as well as at watch time, so a default that could
            // never be used is not quietly written down.
            Some(every) if every >= FASTEST_LOOK => {
                settings.watch_every = Some(every.as_secs() as u32)
            }
            Some(_) => render::stop(
                &format!(
                    "Looking every {value} is faster than deplyd will go, {}s is the floor.",
                    FASTEST_LOOK.as_secs()
                ),
                &["deplyd remember every 5m".into()],
            ),
            None => render::stop(
                &format!("'{value}' is not a length of time."),
                &["deplyd remember every 5m".into()],
            ),
        },
        "depth" => match value.trim().parse::<u32>() {
            Ok(depth) if depth > 0 => settings.depth = Some(depth),
            _ => render::stop(
                &format!("A depth is a whole number of commits, not '{value}'."),
                &["deplyd remember depth 500".into()],
            ),
        },
        "take" => match value.trim().parse::<u32>() {
            Ok(take) if (1..=1000).contains(&take) => settings.take = Some(take),
            _ => render::stop(
                &format!("Take is a whole number from 1 to 1000, not '{value}'."),
                &["deplyd remember take 20".into()],
            ),
        },
        "skip" => match value.trim().parse::<u32>() {
            Ok(skip) => settings.skip = Some(skip),
            _ => render::stop(
                &format!("Skip is a whole number of changes, not '{value}'."),
                &["deplyd remember skip 10".into()],
            ),
        },
        "repo" => {
            let path = PathBuf::from(value);
            if !path.is_dir() {
                render::stop(
                    &format!("No such directory: {value}"),
                    &["deplyd remember repo <path to a repo>".into()],
                );
            }
            let full = path.canonicalize().unwrap_or(path);
            if !full.join(".git").exists() {
                // A path that cannot work leaves every later run failing here.
                render::stop(
                    &format!("Not a git repository: {}", full.display()),
                    &["Point at the root of a clone, the directory holding .git".into()],
                );
            }
            settings.repo_path = Some(without_verbatim_prefix(&full.to_string_lossy()));
        }
        _ => render::stop("What should be remembered?", &usage),
    }

    match settings.save() {
        Ok(path) => {
            println!("{}Saved to {}{:#}", term::OK, path.display(), term::OK);
            if let Some(author) = &settings.author {
                println!("  author = {author}");
            }
            if let Some(environment) = &settings.environment {
                println!("  environment = {environment}");
            }
            if let Some(repo) = &settings.repo_path {
                println!("  repoPath = {repo}");
            }
            if let Some(every) = settings.watch_every {
                println!("  watchEvery = {every}s");
            }
            if let Some(depth) = settings.depth {
                println!("  depth = {depth}");
            }
            if let Some(take) = settings.take {
                println!("  take = {take}");
            }
            if let Some(skip) = settings.skip {
                println!("  skip = {skip}");
            }
        }
        Err(error) => render::stop(&format!("Could not save settings: {error}"), &[]),
    }
}

/// canonicalize() answers `\\?\C:\...` on Windows, which other programs and people
/// do not read as a path.
fn without_verbatim_prefix(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{rest}");
    }
    path.strip_prefix(r"\\?\").unwrap_or(path).to_string()
}

/// Bare names, one per line, for the shell to complete against.
fn complete(repo: &Repo, settings: &Settings, what: Option<&str>) {
    match what {
        Some("environments") => {
            // No author: completion must work before one is configured.
            let Ok(context) = Context::build(repo.root(), None, settings.clone()) else {
                return;
            };
            for name in &context.environments {
                println!("{}", term::clean(name));
            }
        }
        Some("authors") => {
            let Some(branch) = repo.default_branch() else {
                return;
            };
            for (_, name) in repo.authors(&branch) {
                println!("{}", term::clean(&name));
            }
        }
        _ => {}
    }
}

fn gh_install_hint() -> &'static str {
    if cfg!(windows) {
        "winget install GitHub.cli"
    } else if cfg!(target_os = "macos") {
        "brew install gh"
    } else {
        "see https://github.com/cli/cli#installation"
    }
}

/// The subcommands a verb offers, hidden ones left out. `path` is the words
/// after the binary name, so an empty one asks the root.
fn visible_children<'a>(path: impl Iterator<Item = &'a str>) -> Vec<String> {
    let built = <Cli as clap::CommandFactory>::command();
    let mut here = &built;
    for word in path {
        match here.get_subcommands().find(|sub| sub.get_name() == word) {
            Some(found) => here = found,
            None => return Vec::new(),
        }
    }
    here.get_subcommands()
        .filter(|sub| !sub.is_hide_set())
        .map(|sub| sub.get_name().to_string())
        .collect()
}

/// Which verb's `--help` was asked for, resolved the way clap resolves it so
/// that `deplyd st --help` counts as `status`.
fn help_subject() -> Option<String> {
    let built = <Cli as clap::CommandFactory>::command();
    let word = std::env::args().skip(1).find(|a| !a.starts_with('-'))?;

    if let Some(exact) = built.get_subcommands().find(|s| s.get_name() == word) {
        return Some(exact.get_name().to_string());
    }
    // A prefix counts only while it still names one verb, as at parse time.
    let mut matching = built
        .get_subcommands()
        .filter(|s| s.get_name().starts_with(&word));
    let first = matching.next()?;
    matching
        .next()
        .is_none()
        .then(|| first.get_name().to_string())
}

/// The words the reports use, under the help of the verbs that print them. On
/// the root help this was a wall nobody asked for.
fn show_reading_key(verb: Option<&str>) {
    let (status, watch) = (Some("status") == verb, Some("watch") == verb);
    if !status && !watch {
        return;
    }

    println!();
    println!("{}Per target{:#}", term::ACCENT, term::ACCENT);
    key(
        term::OK,
        "DEPLYD",
        "built and released; no newer deploy failing or in flight",
    );
    key(
        term::WARN,
        "UNCERTAIN",
        "a newer deploy did not complete, a step failed, or the commit read badly",
    );
    key(
        term::WARN,
        "skipped",
        "steps the run skipped - changes to those are not live",
    );

    println!();
    println!("{}Per change{:#}", term::ACCENT, term::ACCENT);
    key(
        term::OK,
        "DEPLYD",
        "the commit, or an equivalent cherry-pick, is in the deploy",
    );
    key(
        term::BAD,
        "REVERTED",
        "it shipped, then was undone before the deployed commit",
    );
    key(
        term::BAD,
        "NOT DEPLYD",
        "neither the commit nor an equivalent change is there",
    );
    key(
        term::WARN,
        "NOT MERGED",
        "still open, or closed without merging",
    );
    key(
        term::WARN,
        "NOT COVERED",
        "it changed no path any target covers",
    );

    println!();
    println!("{}Exit codes{:#}", term::ACCENT, term::ACCENT);
    if status {
        println!(
            "  {}status pr{:#} and {}status commit{:#} answer with one:",
            term::OK,
            term::OK,
            term::OK,
            term::OK
        );
    } else {
        println!(
            "  {}watch pr{:#} and {}watch commit{:#} stop on the one status gives,",
            term::OK,
            term::OK,
            term::OK,
            term::OK
        );
        println!("  once it is live, cannot go live, or --for runs out:");
    }
    println!("  0 verified               1 deplyd");
    println!("  2 could not run          3 not deplyd or not covered");
    println!("  4 reverted               5 not merged");
    println!("  6 no such PR             7 deplyd, but see UNCERTAIN");
    if watch {
        println!("  A watch that waits for nothing in particular exits 0.");
    }
    println!();
}

/// One row of the key: the word in the colour the reports print it, then what
/// it means.
fn key(style: anstyle::Style, word: &str, meaning: &str) {
    println!(
        "  {style}{word:<12}{style:#}{}{meaning}{:#}",
        term::DIM,
        term::DIM
    );
}

/// Writes the settings, or says why it could not. Swallowed, this loses a hook
/// silently: the list on screen would not be the one that runs.
fn save_settings(settings: &Settings) {
    if let Err(error) = settings.save() {
        render::stop(
            &format!("Could not write the settings: {error}"),
            &["Nothing was changed.".into()],
        );
    }
}

/// Writes this watch into wherever the machine looks at login. The arguments are
/// this run's own, minus the flag that asked for it. Returns the entry's id.
fn register_at_start(repo: &Repo, at_boot: bool) -> Result<String, String> {
    use deplyd_core::startup::{self, Entry};

    let exe = std::env::current_exe()
        .map_err(|error| format!("Could not find deplyd itself: {error}"))?
        .display()
        .to_string();

    let given: Vec<String> = std::env::args().skip(1).collect();
    let root = repo.root().display().to_string();
    let args = cli::args_for_startup(&given, &root);

    // Asking twice should not mean two of them at every start.
    let held: Vec<Entry> = startup::all()
        .into_iter()
        .filter(|entry| entry.at_boot == at_boot)
        .collect();
    if let Some(existing) = startup::matching(&held, &root, &args) {
        let mut existing = existing.clone();
        if !existing.enabled {
            existing = startup::set_enabled(&existing.id, true)?;
        }
        render::startup_already(&existing);
        return Ok(existing.id);
    }

    let id = startup::new_id(std::process::id());
    let written = if at_boot {
        startup::install_at_boot(&id, &exe)?
    } else {
        startup::install(&id, &exe)?.display().to_string()
    };
    let entry = Entry {
        id: id.clone(),
        args,
        repo: repo.root().display().to_string(),
        enabled: true,
        created_at: deplyd_core::watchers::now(),
        os_file: written.clone(),
        at_boot,
    };
    entry
        .save()
        .map_err(|error| format!("Wrote {written}, but not its record: {error}"))?;

    render::startup_registered(&entry);
    Ok(id)
}

/// What the machine calls at login. Starts the watch, or does nothing if it has
/// since been turned off - the file it was told to run stays either way.
fn run_at_startup(id: Option<&str>) -> ExitCode {
    use deplyd_core::startup;

    let Some(id) = id.map(str::trim).filter(|id| !id.is_empty()) else {
        return ExitCode::from(2);
    };
    let Ok(entry) = startup::find(id) else {
        return ExitCode::from(2);
    };
    if !entry.enabled {
        return ExitCode::SUCCESS;
    }
    // Logging in again without a reboot would otherwise start a second one.
    let held = deplyd_core::watchers::all();
    if deplyd_core::watchers::started_by(&held, &entry.id)
        .next()
        .is_some()
    {
        return ExitCode::SUCCESS;
    }

    match start_boot_entry(&entry) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(2),
    }
}

/// `watch start`: starts a watch that starts at boot now, without waiting for the
/// next boot.
fn run_boot_entry(id: Option<&str>) {
    let hint = ["deplyd list watchers lists them.".to_string()];
    let Some(id) = id.map(str::trim).filter(|id| !id.is_empty()) else {
        render::stop("Which one?", &hint);
    };
    let entry = deplyd_core::startup::find(id).unwrap_or_else(|why| render::stop(&why, &hint));
    // Turned off is not an error: systemd would mark the unit failed at every boot.
    if !entry.enabled {
        render::boot_entry_not_started(&entry);
        return;
    }
    let held = deplyd_core::watchers::all();
    if let Some(running) = deplyd_core::watchers::started_by(&held, &entry.id).next() {
        let message = format!("{} is already running, as {}.", entry.id, running.id);
        render::stop(&message, &hint);
    }
    if let Err(why) = start_boot_entry(&entry) {
        render::stop(&why, &[]);
    }
    render::boot_entry_started(&entry);
}

/// Starts the watch a boot entry keeps, as a detached copy of deplyd.
fn start_boot_entry(entry: &deplyd_core::startup::Entry) -> Result<(), String> {
    // entry.id, not the argument: `find` accepts a prefix, so `watch start abc`
    // for abc123 would write into abc.log while everything else says abc123.
    let log = deplyd_core::startup::directory().join(format!("{}.log", entry.id));
    let mut args = entry.args.clone();
    args.extend(["--startup-id".to_string(), entry.id.clone()]);
    deplyd_core::gateway::background::respawn(&args, &log)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// `watchers`: what is running in the background, and how to stop it.
fn watchers(action: &WatchAction) {
    use deplyd_core::watchers;

    match action {
        WatchAction::Stop { id } => {
            let Some(id) = id.as_deref().filter(|id| !id.trim().is_empty()) else {
                render::stop(
                    "Which watcher?",
                    &["deplyd list watchers lists them.".into()],
                );
            };
            stop_watcher_or_boot_entry(id);
        }
        WatchAction::Restart { id } => restart_watchers(id.as_deref()),
        WatchAction::Log { id } => {
            let Some(id) = id.as_deref().filter(|id| !id.trim().is_empty()) else {
                render::stop(
                    "Which watcher?",
                    &["deplyd list watchers lists them.".into()],
                );
            };
            let found =
                watchers::find(id).or_else(|why| find_latest_started_by_entry(id).ok_or(why));
            match found {
                Ok(watcher) => render::watcher_log(&watcher),
                Err(why) => render::stop(&why, &["deplyd list watchers lists them.".into()]),
            }
        }
        // Everything else `watch` can be asked is handled before this point.
        WatchAction::Pr { .. }
        | WatchAction::Commit { .. }
        | WatchAction::Start { .. }
        | WatchAction::Startup { .. } => {
            unreachable!("handled earlier")
        }
    }
}

/// Finds the newest watcher a boot entry started, so a "next boot" row's id
/// still has a log to show.
fn find_latest_started_by_entry(id: &str) -> Option<deplyd_core::watchers::Watcher> {
    let entry = deplyd_core::startup::find(id).ok()?;
    // all() is newest first.
    deplyd_core::watchers::all()
        .into_iter()
        .find(|watcher| watcher.startup_id == entry.id)
}

/// Stops a background watcher and keeps it from coming back at boot, whether the
/// id names the watcher or the boot entry that starts it.
fn stop_watcher_or_boot_entry(id: &str) {
    use deplyd_core::{startup, watchers};

    let hint = ["deplyd list watchers lists them.".to_string()];
    let (watcher, entry) = match (watchers::find(id), startup::find(id)) {
        // Both names for one thing: the entry and the watcher it started.
        (Ok(watcher), Ok(entry)) if watcher.startup_id == entry.id => (Some(watcher), Some(entry)),
        (Ok(_), Ok(_)) => render::stop(&format!("{id} names more than one."), &hint),
        (Ok(watcher), Err(_)) => {
            // An empty id would match every entry as a prefix.
            let entry = Some(watcher.startup_id.as_str())
                .filter(|id| !id.is_empty())
                .and_then(|id| startup::find(id).ok());
            (Some(watcher), entry)
        }
        (Err(_), Ok(entry)) => (None, Some(entry)),
        (Err(why), Err(_)) => render::stop(&why, &hint),
    };

    let mut live: Vec<String> = Vec::new();
    if let Some(watcher) = watcher.filter(watchers::Watcher::is_live) {
        live.push(watcher.id);
    }
    // Every watcher the entry started goes too, not only the one named.
    let held = watchers::all();
    let started = entry
        .iter()
        .flat_map(|entry| watchers::started_by(&held, &entry.id));
    for watcher in started {
        if !live.contains(&watcher.id) {
            live.push(watcher.id.clone());
        }
    }

    let enabled = entry.filter(|entry| entry.enabled);
    if live.is_empty() && enabled.is_none() {
        let message = format!("{id} is not running, and does not start at boot.");
        render::stop(&message, &hint);
    }

    for id in &live {
        match watchers::request_stop(id) {
            Ok(watcher) => render::watcher_stopping(&watcher),
            Err(why) => render::stop(&why, &hint),
        }
    }
    if let Some(entry) = enabled {
        match startup::set_enabled(&entry.id, false) {
            Ok(entry) => render::startup_disabled(&entry),
            Err(why) => render::stop(&why, &hint),
        }
    }
}

/// Hands the whole watch over to a detached copy of deplyd and returns. The
/// child gets this command line with the background flag dropped and its id
/// added, so it runs the watch that was asked for, not a reconstruction.
fn start_in_background(
    context: &Context,
    repo: &Repo,
    plan: &WatchPlan,
    startup_id: String,
) -> ExitCode {
    use deplyd_core::watchers::{self, Watcher};

    // One in, the stalest out: the directory stays bounded for someone who
    // starts watchers and never lists them.
    watchers::tidy();

    let id = watchers::new_id(std::process::id());
    let log = watchers::directory().join(format!("{id}.log"));

    let given: Vec<String> = std::env::args().skip(1).collect();
    let args = cli::args_for_watcher(&given, &repo.root().display().to_string());

    // Written before the child exists: it looks its own record up on the way in,
    // and one that arrives late is a watcher that never heartbeats, never hears
    // a stop, and cannot be listed.
    let mut watcher = Watcher {
        id: id.clone(),
        pid: 0,
        repo: repo.root().display().to_string(),
        environment: context.environment.clone(),
        author: context.author.clone().unwrap_or_default(),
        every_secs: plan.every.as_secs(),
        started_at: watchers::now(),
        last_seen: watchers::now(),
        last_look: None,
        stop_requested: false,
        stopped_at: None,
        log: log.display().to_string(),
        startup_id,
        args,
    };
    if let Err(error) = watcher.save() {
        render::stop(
            &format!("Could not write its record: {error}"),
            &[
                "Nothing was started: a watcher nothing can list or stop is worse".into(),
                "than no watcher at all.".into(),
            ],
        );
    }
    if let Err(why) = launch_watcher(&mut watcher, None) {
        render::stop(&why, &[]);
    }

    render::watcher_started(&watcher);
    ExitCode::SUCCESS
}

/// Starts the watch a saved record describes, as a detached copy of deplyd.
fn launch_watcher(
    watcher: &mut deplyd_core::watchers::Watcher,
    replaces: Option<&str>, // a watcher it waits for to stop before its first look
) -> Result<(), String> {
    let mut args = watcher.args.clone();
    args.extend(["--watcher-id".to_string(), watcher.id.clone()]);
    if let Some(replaces) = replaces {
        args.extend(["--replaces".to_string(), replaces.to_string()]);
    }
    match deplyd_core::gateway::background::respawn(&args, Path::new(&watcher.log)) {
        Ok(pid) => {
            watcher.pid = pid;
            let _ = watcher.save();
            Ok(())
        }
        Err(error) => {
            // The record exists but nothing is running, so it is closed off
            // rather than left looking like something that went quiet.
            watcher.mark_stopped();
            Err(error.to_string())
        }
    }
}

/// Stops background watchers and starts each again from the same command line,
/// so they run the deplyd that is installed now.
fn restart_watchers(id: Option<&str>) {
    use deplyd_core::watchers::{self, State, Watcher};

    let hint = ["deplyd list watchers lists them.".to_string()];
    let chosen: Vec<Watcher> = match id.map(str::trim).filter(|id| !id.is_empty()) {
        Some(id) => {
            let watcher = watchers::find(id).unwrap_or_else(|why| render::stop(&why, &hint));
            if !watcher.is_live() {
                let message = format!("{} is not running.", watcher.id);
                render::stop(&message, &hint);
            }
            vec![watcher]
        }
        None => watchers::all()
            .into_iter()
            .filter(|watcher| watcher.state() == State::Running)
            .collect(),
    };
    if chosen.is_empty() {
        render::nothing_to_restart();
        return;
    }

    let mut restarting: Vec<(Watcher, Vec<String>)> = Vec::new();
    for watcher in chosen {
        let args = find_args_to_restart(&watcher);
        if args.is_empty() {
            render::watcher_cannot_restart(&watcher);
        } else {
            restarting.push((watcher, args));
        }
    }
    if restarting.is_empty() {
        return;
    }

    render::restarting_watchers(restarting.len());
    let longest = restarting
        .iter()
        .map(|(watcher, _)| watcher.every_secs)
        .max();
    for (index, (old, args)) in restarting.into_iter().enumerate() {
        // Ids are time and pid, and these all start from one process in one second.
        let id = watchers::new_id(std::process::id().wrapping_add(index as u32));
        let log = watchers::directory().join(format!("{id}.log"));
        let mut watcher = Watcher {
            id,
            pid: 0,
            started_at: watchers::now(),
            last_seen: watchers::now(),
            last_look: None,
            stop_requested: false,
            stopped_at: None,
            log: log.display().to_string(),
            args,
            ..old.clone()
        };
        let started = watcher
            .save()
            .map_err(|error| format!("Could not write its record: {error}"))
            .and_then(|()| launch_watcher(&mut watcher, Some(&old.id)));
        if let Err(why) = started {
            let message = format!("{} did not start again, so it keeps running: {why}", old.id);
            render::refuse(&message, &[]);
            continue;
        }
        // One that finished in the meantime has nothing left to stop.
        let _ = watchers::request_stop(&old.id);
        render::watcher_restarted(&old, &watcher);
    }
    render::restart_takeover(longest.unwrap_or(0));
}

/// Finds the command line to start a watcher again with: its own, or the one its
/// boot entry keeps for a watcher started before deplyd remembered it. Empty
/// when there is neither.
fn find_args_to_restart(watcher: &deplyd_core::watchers::Watcher) -> Vec<String> {
    if !watcher.args.is_empty() {
        return watcher.args.clone();
    }
    if watcher.startup_id.is_empty() {
        return Vec::new();
    }
    let Ok(entry) = deplyd_core::startup::find(&watcher.startup_id) else {
        return Vec::new();
    };
    let mut given = entry.args;
    given.extend(["--startup-id".to_string(), entry.id]);
    cli::args_for_watcher(&given, &entry.repo)
}

/// `hooks`: the scripts a watcher kicks, and the three things you do to them.
fn hooks(settings: &mut Settings, action: &HookAction) {
    match action {
        HookAction::Add { path } => {
            let full = absolute(path);
            let shown = full.display().to_string();

            if !full.is_file() {
                render::stop(
                    &format!("No such file: {shown}"),
                    &["A hook is a script deplyd starts, so it has to be there first.".into()],
                );
            }
            if settings.hooks.iter().any(|held| held == &shown) {
                render::stop(
                    &format!("Already a hook: {shown}"),
                    &["deplyd list hooks lists them.".into()],
                );
            }

            settings.hooks.push(shown.clone());
            save_settings(settings);
            render::stop_free(&format!("Added {shown}"), &settings.hooks);
        }
        HookAction::Remove { path } => {
            let shown = absolute(path).display().to_string();
            let before = settings.hooks.len();
            // Matched on the full path, or on what the user typed, because the
            // list prints full paths and people paste what they typed.
            settings.hooks.retain(|held| held != &shown && held != path);

            if settings.hooks.len() == before {
                render::stop(
                    &format!("Not a hook: {path}"),
                    &["deplyd list hooks lists them.".into()],
                );
            }
            save_settings(settings);
            render::stop_free(&format!("Removed {shown}"), &settings.hooks);
        }
        HookAction::Test => {
            if settings.hooks.is_empty() {
                render::stop(
                    "No hooks registered, so there is nothing to test.",
                    &["deplyd hooks add <script>".into()],
                );
            }
            let sample = deplyd_core::watch::sample_event_json();
            render::hook_results(&run_hooks(&settings.hooks, &sample), true);
        }
    }
}

/// A path as the user typed it, made absolute so the list means one thing from
/// whatever directory a watcher happens to run in.
fn absolute(path: &str) -> PathBuf {
    let given = PathBuf::from(path);
    let full = if given.is_absolute() {
        given
    } else {
        std::env::current_dir()
            .map(|here| here.join(&given))
            .unwrap_or(given)
    };
    // Rebuilt from its parts, so a path typed with forward slashes is not
    // written down half one way and half the other.
    full.components().collect()
}

/// Kicks every hook with one event, and says how each went. A hook that fails is
/// reported and the rest still run: they are notifications, not steps in a chain.
fn run_hooks(hooks: &[String], payload: &str) -> Vec<(String, Result<String, String>)> {
    hooks
        .iter()
        .map(|path| run_one_hook(path, payload))
        .collect()
}

/// Hands an event to every hook. Called after the event is printed, so what
/// deplyd saw is on screen whatever the hooks do with it. A hook that fails is a
/// notification, not a step the deploy depends on.
/// Takes the hooks from the settings file, or keeps the last ones read when it
/// cannot be read, saying so once per new problem.
fn reread_hooks(hooks: &mut Vec<String>, settings_unread: &mut Option<String>) {
    match Settings::read(&settings_path()) {
        Ok(settings) => {
            *hooks = settings.hooks;
            *settings_unread = None;
        }
        Err(why) => {
            if settings_unread.as_deref() != Some(why.as_str()) {
                render::watch_settings_unread(&why);
            }
            *settings_unread = Some(why);
        }
    }
}

fn kick_hooks(
    hooks: &[String],
    event: &deplyd_core::watch::Event,
    record: &mut Option<deplyd_core::watchers::Watcher>,
    json: bool,
) {
    if hooks.is_empty() {
        return;
    }
    let payload = serde_json::to_string(event).unwrap_or_default();
    let mut failed = Vec::new();

    for path in hooks {
        let (path, outcome) = run_one_hook(path, &payload);
        if outcome.is_err() {
            failed.push((path, outcome));
        }
        // Between hooks, not after all of them: each may take its full timeout,
        // and a watcher that has not stamped reads as lost - then refuses to stop.
        if let Some(watcher) = record.as_mut() {
            watcher.beat();
        }
    }

    if !failed.is_empty() && !json {
        render::hook_results(&failed, false);
    }
}

/// One hook, kicked and reported on.
fn run_one_hook(path: &str, payload: &str) -> (String, Result<String, String>) {
    let outcome = deplyd_core::gateway::hook::run(
        Path::new(path),
        payload,
        deplyd_core::gateway::hook::DEFAULT_TIMEOUT,
    );
    let told = match outcome {
        Ok(done) if done.ok() => Ok("ok".to_string()),
        Ok(done) => {
            let code = done
                .code
                .map(|c| c.to_string())
                .unwrap_or_else(|| "signal".into());
            Err(if done.stderr.is_empty() {
                format!("exit {code}")
            } else {
                format!("exit {code}: {}", done.stderr.lines().next().unwrap_or(""))
            })
        }
        Err(error) => Err(error.to_string()),
    };
    (path.to_string(), told)
}

/// Nothing was read, because there was nothing left to read with. Said rather
/// than worked around: retrying is what spent it.
fn stop_for_spent_allowance(wait: std::time::Duration) -> ! {
    render::stop(
        "GitHub's hourly allowance is spent, so nothing was read.",
        &[
            format!("It refills in {}.", render::spell_duration(wait)),
            "deplyd quota shows what is left.".into(),
        ],
    )
}

/// `quota`: how much of the hourly allowance is left. Worth its own verb because
/// every other verb spends it, and asking costs nothing.
fn show_quota() -> ExitCode {
    // No repository asked for: the allowance belongs to the account, and you may
    // well be asking because something else already refused.
    let github = match stub::FileTransport::from_environment() {
        Some(files) => GitHub::new(Box::new(files), DEPLYD_OWNER.into(), DEPLYD_NAME.into()),
        None => {
            let found = match credential::find() {
                Ok(found) => found,
                Err(error) => render::stop(
                    &error.to_string(),
                    &[gh_install_hint().into(), "gh auth login".into()],
                ),
            };
            match ReadOnlyHttp::new(found.token, GITHUB_API.to_string()) {
                Ok(http) => GitHub::new(Box::new(http), DEPLYD_OWNER.into(), DEPLYD_NAME.into()),
                Err(error) => render::stop(&error.to_string(), &[]),
            }
        }
    };

    match github.quota() {
        Ok(quota) => {
            render::quota(&quota);
            ExitCode::SUCCESS
        }
        Err(error) => render::stop(
            &format!("Could not read the allowance: {error}"),
            &["GitHub states it on every answer, including a refusal.".into()],
        ),
    }
}

/// The line that installs the newest release. Installing over an existing copy
/// is the update, so there is nothing separate to print.
fn install_line() -> String {
    if cfg!(windows) {
        format!("irm {DEPLYD_RAW}/install.ps1 | iex")
    } else {
        format!("curl -fsSL {DEPLYD_RAW}/install.sh | sh")
    }
}

/// Asks which release is newest and says whether this is it. A signpost:
/// replacing the binary is the installer's job.
fn show_update() {
    let current = env!("CARGO_PKG_VERSION");

    let asking = |transport| {
        GitHub::new(transport, DEPLYD_OWNER.into(), DEPLYD_NAME.into()).latest_release()
    };
    let latest = match stub::FileTransport::from_environment() {
        Some(files) => asking(Box::new(files)),
        None => credential::find()
            .ok()
            .and_then(|found| ReadOnlyHttp::new(found.token, GITHUB_API.to_string()).ok())
            .and_then(|http| asking(Box::new(http))),
    };

    println!();
    println!("{}deplyd {current}{:#}", term::ACCENT, term::ACCENT);
    println!();

    let latest = latest.map(|tag| term::clean(&tag));
    match latest.as_deref() {
        Some(tag) if tag.trim_start_matches('v') == current => {
            println!("  Up to date: {tag} is the newest release.");
            println!();
            return;
        }
        Some(tag) => println!("  {tag} is out. To update, run:"),
        // Not being able to ask is not the same as being current, so it says which.
        None => println!("  Could not ask which release is newest. To update, run:"),
    }

    println!();
    println!("  {}", install_line());
    println!();
    println!("  That replaces the binary where it already is. Uninstalling first is");
    println!("  not needed, and deplyd cannot do it itself: see deplyd check.");
    println!();
}

/// A signpost, not a deed: deplyd removes nothing but its own finished watcher
/// records, so uninstalling stays the installer's job and this prints the line.
fn show_uninstall() {
    println!();
    println!("{}Removing deplyd{:#}", term::ACCENT, term::ACCENT);
    println!();
    println!("  The installer takes back what it put there. Run:");
    println!();

    let repo = DEPLYD_RAW;
    if cfg!(windows) {
        println!("  & ([scriptblock]::Create((irm {repo}/install.ps1))) -Uninstall");
        println!();
        println!("  Add -Purge to take the remembered defaults and the cache too.");
    } else {
        println!("  curl -fsSL {repo}/install.sh | sh -s -- --uninstall");
        println!();
        println!("  Add --purge to take the remembered defaults and the cache too.");
    }

    println!();
    println!(
        "  Settings live in {}",
        deplyd_core::settings::config_directory().display()
    );
    println!("  deplyd does not delete, so it cannot do this itself. See: deplyd check");
    println!();
}

/// `check`: what the gateway allows, and whether this binary still obeys it.
fn show_self_check() {
    println!();
    println!(
        "{}deplyd read-only self-check{:#}",
        term::ACCENT,
        term::ACCENT
    );
    println!();

    for result in selfcheck::run() {
        let (mark, style) = if result.passed {
            ("PASS", term::OK)
        } else {
            ("FAIL", term::BAD)
        };
        println!(
            "  {:<20}{style}{mark}{style:#}  {}",
            result.name, result.detail
        );
    }

    println!();
    println!(
        "  writes on disk      inside {}",
        deplyd_core::settings::config_directory().display()
    );
    println!(
        "                      defaults, watcher records and logs, and what config init writes"
    );

    // Named separately because it is the one write outside deplyd's own
    // directory, and "only inside" would be a comfortable lie.
    let booted = deplyd_core::startup::all();
    match deplyd_core::startup::os_location() {
        Ok(_) if !booted.is_empty() => {
            let count = booted.len();
            let plural = if count == 1 { "entry" } else { "entries" };
            println!("  and at login, boot  {count} {plural}, each where you asked:");
            for entry in &booted {
                println!("                      {}", entry.os_file);
            }
            println!("                      written when you asked with --at-login or --at-boot");
        }
        Ok(where_) => {
            println!("  and at login, boot  nothing. --at-login would write one into");
            println!("                      {}", where_.display());
            println!("                      --at-boot a scheduled task, or a lingering user unit");
        }
        Err(_) => {}
    }
    println!("  the one git write   fetch, which updates your own remote-tracking refs");
    println!("                      nothing is sent, and a fetch cannot change a remote");

    // deplyd still only reads, but it will start these, and what they do is not
    // deplyd's to promise.
    let hooks = Settings::load().hooks;
    if hooks.is_empty() {
        println!("  hooks               none registered, so nothing else is ever started");
    } else {
        println!(
            "  hooks               {} registered, started on what a watcher sees",
            hooks.len()
        );
        for path in &hooks {
            println!("                      {path}");
        }
        println!("                      deplyd starts these; what they do is yours");
    }
    println!();
    println!(
        "{}  These ran just now, against the code compiled into this binary,{:#}",
        term::DIM,
        term::DIM
    );
    println!(
        "{}  not against source sitting beside it.{:#}",
        term::DIM,
        term::DIM
    );
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remembered_repo_is_saved_without_the_verbatim_prefix() {
        assert_eq!(without_verbatim_prefix(r"\\?\C:\code\app"), r"C:\code\app");
        assert_eq!(
            without_verbatim_prefix(r"\\?\UNC\server\share\app"),
            r"\\server\share\app"
        );
        assert_eq!(without_verbatim_prefix("/home/ada/app"), "/home/ada/app");
    }
}
