//! The command line. A verb says what to do, a flag says how.
//!
//! Options hang off the verbs that use them, so a verb's `--help` lists what it
//! will act on. [`Command::options`] gathers them back up for `main`, filling in
//! the default for anything the verb never offered.

use clap::builder::styling::Styles;
use clap::{Args, Parser, Subcommand};

use crate::term;

/// How many changes a listing shows when nothing says otherwise.
pub const DEFAULT_TAKE: u32 = 10;

/// The help in the same palette as the reports: clap's default is bold and
/// underline only, so the help was the one colourless thing deplyd printed.
fn styles() -> Styles {
    Styles::styled()
        .header(term::ACCENT)
        .usage(term::ACCENT)
        .literal(term::OK)
        .placeholder(term::DIM)
        .error(term::BAD)
        .valid(term::OK)
        .invalid(term::WARN)
}

#[derive(Debug, Parser)]
#[command(
    name = "deplyd",
    about = "Which commit an environment was last deployed from",
    long_about = None,
    version,
    styles = styles(),
    infer_subcommands = true,
    disable_help_subcommand = true,
    subcommand_required = true,
    arg_required_else_help = false
)]
pub struct Cli {
    // Required, so a bare `deplyd` is the same missing-subcommand error as a
    // bare `deplyd list`, worded by the same code. One shape, not two.
    #[command(subcommand)]
    pub command: Command,
}

/// Which repo. Every verb that opens one takes it.
#[derive(Debug, Args, Clone, Default)]
pub struct RepoOption {
    /// Repo to inspect, default: the current directory
    #[arg(short = 'R', long = "repo-path", global = true, value_name = "PATH")]
    pub repo_path: Option<String>,
}

/// Where and whose: the two filters that narrow anything deplyd reports on.
#[derive(Debug, Args, Clone, Default)]
pub struct FilterOptions {
    #[command(flatten)]
    pub repo: RepoOption,

    /// Environment, or a prefix of one: -E prod, -E stag
    #[arg(short = 'E', long = "environment", global = true, value_name = "ENV")]
    pub environment: Option<String>,

    /// Author to filter on, default: git config user.name
    #[arg(short = 'A', long = "author", global = true, value_name = "NAME")]
    pub author: Option<String>,

    /// Every author, not just yours
    #[arg(short = 'N', long = "anyone", global = true, conflicts_with = "author")]
    pub anyone: bool,
}

/// The filters, plus how much history to read.
#[derive(Debug, Args, Clone)]
pub struct ReportOptions {
    #[command(flatten)]
    pub filters: FilterOptions,

    /// How far back to read per target, default 200
    #[arg(short = 'D', long = "depth", global = true, value_name = "N")]
    pub depth: Option<u32>,

    /// How many runs of each deploy workflow to read, default 15
    #[arg(
        short = 'L',
        long = "look-back",
        global = true,
        value_parser = clap::value_parser!(u32).range(1..=100),
        value_name = "RUNS"
    )]
    pub look_back: Option<u32>,

    /// Machine-readable output
    #[arg(short = 'J', long = "json", global = true)]
    pub json: bool,
}

/// How much of a listing to show. A watch reports every change, so only status pages.
#[derive(Debug, Args, Clone)]
pub struct PageOptions {
    /// How many changes to list, default 10
    #[arg(
        short = 'T',
        long = "take",
        global = true,
        value_parser = clap::value_parser!(u32).range(1..=1000),
        value_name = "N"
    )]
    pub take: Option<u32>,

    /// Skip this many, for paging
    #[arg(short = 'S', long = "skip", global = true, value_name = "N")]
    pub skip: Option<u32>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// What each target is running, what is pending, and your changes in it
    #[command(infer_subcommands = true)]
    Status {
        /// Narrow it to one pull request or one commit
        #[command(subcommand)]
        change: Option<Change>,

        #[command(flatten)]
        options: ReportOptions,

        #[command(flatten)]
        page: PageOptions,
    },

    /// Watch for deploys, and for changes going live
    #[command(infer_subcommands = true)]
    Watch {
        /// What to wait for, or which background watcher to act on
        #[command(subcommand)]
        action: Option<WatchAction>,

        /// Stop after this long, e.g. 30m or 2h
        #[arg(long = "for", global = true, value_name = "DURATION")]
        duration: Option<String>,

        /// How often to look, default 60s
        #[arg(long = "every", global = true, value_name = "DURATION")]
        every: Option<String>,

        /// Let go of the terminal and keep watching. deplyd list watchers lists them
        #[arg(short = 'B', long = "background", global = true)]
        background: bool,

        /// Also start this watch when you log in. Implies --background
        #[arg(long = "at-login", global = true, conflicts_with = "at_boot")]
        at_login: bool,

        /// Also start this watch when the machine starts, logged in or not. For
        /// servers; needs an elevated shell on Windows. Implies --background
        #[arg(long = "at-boot", global = true)]
        at_boot: bool,

        /// Hidden: set on the copy that background starts, so it knows it is the
        /// one doing the watching rather than the one asking for it.
        #[arg(long = "watcher-id", hide = true, global = true, value_name = "ID")]
        watcher_id: Option<String>,

        /// Hidden: set by the boot entry that started this watch, so its record
        /// can say so.
        #[arg(long = "startup-id", hide = true, global = true, value_name = "ID")]
        startup_id: Option<String>,

        /// Hidden: set by `watch restart`, so the new watcher waits for the one it
        /// replaces to stop before its first look.
        #[arg(long = "replaces", hide = true, global = true, value_name = "ID")]
        replaces: Option<String>,

        #[command(flatten)]
        options: ReportOptions,
    },

    /// Values that the -E and -A filters accept, and recent deploy runs
    #[command(infer_subcommands = true, arg_required_else_help = false)]
    List {
        #[command(subcommand)]
        what: ListWhat,

        #[command(flatten)]
        repo: RepoOption,
    },

    /// What auto-configuration concluded about this repo
    #[command(infer_subcommands = true)]
    Config {
        #[command(subcommand)]
        action: Option<ConfigAction>,

        #[command(flatten)]
        filters: FilterOptions,
    },

    /// Register or test the scripts a watcher kicks
    #[command(infer_subcommands = true, arg_required_else_help = false)]
    Hooks {
        #[command(subcommand)]
        action: HookAction,
    },

    /// Keep a default author, environment, repo, depth, take, skip or every
    Remember {
        /// author, environment, repo, depth, take, skip or every
        what: Option<String>,
        /// The value to remember, or reset to forget it
        value: Option<String>,
    },

    /// What is left of GitHub's hourly allowance
    Quota,

    /// Prove it can only read
    Check,

    /// Whether a newer deplyd is out, and how to get it
    Update,

    /// How to remove deplyd from this machine
    Uninstall,

    /// Shell completion scripts
    Completions {
        /// bash, zsh, fish, powershell or elvish
        shell: clap_complete::Shell,
    },

    /// Bare names for the shell to complete against. Hidden: the shell calls it,
    /// people do not.
    #[command(hide = true)]
    Complete {
        /// environments or authors
        what: Option<String>,

        #[command(flatten)]
        repo: RepoOption,
    },
}

/// The one change being asked about. `status` reports on it and `watch` waits for
/// it, and either way it is a pull request or a commit, never both.
#[derive(Debug, Subcommand, Clone)]
pub enum Change {
    /// One pull request
    Pr {
        /// The pull request number
        number: Option<String>,
    },

    /// One commit: a sha, branch, tag or HEAD
    Commit {
        /// A sha, branch, tag or HEAD
        reference: Option<String>,
    },

    /// What one deploy run brought, per target. Not for watch
    Run {
        /// The run ID, or the run's URL
        id: Option<String>,
    },
}

#[derive(Debug, Subcommand, Clone)]
pub enum StartupAction {
    /// What the machine calls at boot. The shell calls it, people do not
    Run { id: Option<String> },
}

/// What `watch` was asked to do. `pr` and `commit` repeat what `status` takes
/// rather than sharing its enum: `stop` and `log` mean nothing under `status`.
#[derive(Debug, Subcommand, Clone)]
pub enum WatchAction {
    /// One pull request
    Pr {
        /// The pull request number
        number: Option<String>,
    },

    /// One commit: a sha, branch, tag or HEAD
    Commit {
        /// A sha, branch, tag or HEAD
        reference: Option<String>,
    },

    /// Ask a background watcher to stop, or keep one from starting at boot
    Stop {
        /// The id, or enough of it to be unambiguous
        id: Option<String>,
    },

    /// Start a background watcher again, or every running one, on this version
    Restart {
        /// The id, or enough of it to be unambiguous
        id: Option<String>,
    },

    /// Start a watch that starts at boot now, without waiting for the next boot
    // Boot files written before the rename call `watch run`.
    #[command(alias = "run")]
    Start {
        /// The id, or enough of it to be unambiguous
        id: Option<String>,
    },

    /// What a background watcher last said
    Log {
        /// The id, or enough of it to be unambiguous
        id: Option<String>,
    },

    /// What boot files written before `watch run` existed still call
    #[command(hide = true)]
    Startup {
        #[command(subcommand)]
        action: StartupAction,
    },
}

impl WatchAction {
    /// The change it is waiting for, where there is one.
    pub fn change(&self) -> Option<Change> {
        match self {
            WatchAction::Pr { number } => Some(Change::Pr {
                number: number.clone(),
            }),
            WatchAction::Commit { reference } => Some(Change::Commit {
                reference: reference.clone(),
            }),
            _ => None,
        }
    }
}

#[derive(Debug, Subcommand, Clone)]
pub enum HookAction {
    /// Register a script
    Add {
        /// Path to the script
        path: String,
    },
    /// Stop kicking a script. It is not deleted.
    Remove {
        /// Path as `deplyd list hooks` lists it
        path: String,
    },
    /// Run every hook once with a made-up event, to see what they do
    Test,
}

#[derive(Debug, Subcommand, Clone)]
pub enum ListWhat {
    /// Names that -A accepts
    Authors,

    /// Environments that -E accepts
    Environments,

    /// Recent deploy runs, with the ID that `status run` takes
    Runs {
        /// Environment, or a prefix of one: -E prod, -E stag
        #[arg(short = 'E', long = "environment", value_name = "ENV")]
        environment: Option<String>,
    },

    /// What is watching in the background
    Watchers,

    /// Scripts a watcher kicks when something happens
    Hooks,
}

#[derive(Debug, Subcommand, Clone)]
pub enum ConfigAction {
    /// Write that conclusion to a settings file, to correct by hand
    Init {
        /// Rewrite a .deplyd.json that is already there
        #[arg(short = 'F', long = "force")]
        force: bool,
    },
}

/// Every option, gathered from whichever verb carried it. A verb that does not
/// offer one gets its default, which is what not being asked for means anyway.
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub environment: Option<String>,
    pub author: Option<String>,
    pub anyone: bool,
    pub depth: Option<u32>,
    pub look_back: Option<u32>,
    pub take: Option<u32>,
    pub skip: Option<u32>,
    pub repo_path: Option<String>,
    pub json: bool,
    pub force: bool,
}

impl Options {
    fn from_filters(filters: &FilterOptions) -> Self {
        Self {
            environment: filters.environment.clone(),
            author: filters.author.clone(),
            anyone: filters.anyone,
            repo_path: filters.repo.repo_path.clone(),
            ..Self::default()
        }
    }

    fn from_report(report: &ReportOptions) -> Self {
        Self {
            depth: report.depth,
            look_back: report.look_back,
            json: report.json,
            ..Self::from_filters(&report.filters)
        }
    }
}

impl Command {
    pub fn options(&self) -> Options {
        match self {
            Command::Status { options, page, .. } => Options {
                take: page.take,
                skip: page.skip,
                ..Options::from_report(options)
            },
            Command::Watch { options, .. } => Options::from_report(options),
            Command::Config { action, filters } => Options {
                force: matches!(action, Some(ConfigAction::Init { force: true })),
                ..Options::from_filters(filters)
            },
            Command::List { what, repo } => Options {
                environment: match what {
                    ListWhat::Runs { environment } => environment.clone(),
                    _ => None,
                },
                repo_path: repo.repo_path.clone(),
                ..Options::default()
            },
            Command::Complete { repo, .. } => Options {
                repo_path: repo.repo_path.clone(),
                ..Options::default()
            },
            _ => Options::default(),
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Command::Status { change, .. } => match change {
                None => "status",
                Some(Change::Pr { .. }) => "status pr",
                Some(Change::Commit { .. }) => "status commit",
                Some(Change::Run { .. }) => "status run",
            },
            Command::Watch { action, .. } => match action {
                None => "watch",
                Some(WatchAction::Pr { .. }) => "watch pr",
                Some(WatchAction::Commit { .. }) => "watch commit",
                Some(WatchAction::Stop { .. }) => "watch stop",
                Some(WatchAction::Restart { .. }) => "watch restart",
                Some(WatchAction::Start { .. }) => "watch start",
                Some(WatchAction::Log { .. }) => "watch log",
                Some(WatchAction::Startup { .. }) => "watch startup run",
            },
            Command::List { what, .. } => match what {
                ListWhat::Authors => "list authors",
                ListWhat::Environments => "list environments",
                ListWhat::Runs { .. } => "list runs",
                ListWhat::Watchers => "list watchers",
                ListWhat::Hooks => "list hooks",
            },
            Command::Config { action, .. } => match action {
                None => "config",
                Some(ConfigAction::Init { .. }) => "config init",
            },
            Command::Hooks { action } => match action {
                HookAction::Add { .. } => "hooks add",
                HookAction::Remove { .. } => "hooks remove",
                HookAction::Test => "hooks test",
            },
            Command::Remember { .. } => "remember",
            Command::Quota => "quota",
            Command::Check => "check",
            Command::Update => "update",
            Command::Uninstall => "uninstall",
            Command::Completions { .. } => "completions",
            Command::Complete { .. } => "complete",
        }
    }
}

/// Reads a pull request number, accepting the `#412` spelling people paste.
pub fn read_pull_request_number(value: Option<&String>) -> Result<u32, String> {
    let Some(text) = value.map(|v| v.trim()) else {
        return Err("Which pull request?".into());
    };
    if text.is_empty() {
        return Err("Which pull request?".into());
    }

    let digits = text.trim_start_matches('#');
    match digits.parse::<u32>() {
        Ok(number) if number > 0 => Ok(number),
        _ => Err(format!("Not a pull request number: {text}")),
    }
}

/// The run ID, typed alone or inside the run's URL: `.../actions/runs/12345678901`.
pub fn read_run_id(value: Option<&String>) -> Result<u64, String> {
    let Some(text) = value.map(|v| v.trim()).filter(|text| !text.is_empty()) else {
        return Err("Which run?".into());
    };

    let id = match text.split_once("/actions/runs/") {
        Some((_, rest)) => rest.split(['/', '?', '#']).next().unwrap_or_default(),
        None => text,
    };
    match id.parse::<u64>() {
        Ok(id) if id > 0 => Ok(id),
        _ => Err(format!("Not a run ID: {text}")),
    }
}

/// Whether this command line should hand the watch to a detached copy. Its own
/// function so it can be tested without starting anything: getting it wrong is
/// deplyd spawning deplyd until something stops it.
pub fn should_detach(command: &Command) -> bool {
    match command {
        Command::Watch {
            background,
            at_login,
            at_boot,
            watcher_id,
            ..
        } => (*background || *at_login || *at_boot) && watcher_id.is_none(),
        _ => false,
    }
}

/// The command line a login or boot entry should remember. `--at-login` and
/// `--at-boot` go, or every start registers another; `--background` stays, or a
/// start begins a watch with nothing in `deplyd list watchers` and no way to stop
/// it. The repo is pinned, since a machine starting up is in no directory in
/// particular.
pub fn args_for_startup(given: &[String], repo_root: &str) -> Vec<String> {
    // --watcher-id goes too: it names one run, and a boot that replayed it would
    // beat against a record belonging to a watcher that stopped months ago.
    let mut args = without_option(given, "--watcher-id");
    args.retain(|arg| !matches!(arg.as_str(), "--at-login" | "--at-boot"));

    if !args
        .iter()
        .any(|arg| matches!(arg.as_str(), "--background" | "-B"))
    {
        args.push("--background".into());
    }
    pin_repo_path(&args, repo_root)
}

/// The command line a background watcher runs. The flags that detach or register
/// a watch go, or the watcher would start another one, and the repo is pinned so
/// it does not depend on the directory it inherits.
pub fn args_for_watcher(given: &[String], repo_root: &str) -> Vec<String> {
    let args: Vec<String> = given
        .iter()
        .filter(|arg| {
            !matches!(
                arg.as_str(),
                "--background" | "-B" | "--at-login" | "--at-boot"
            )
        })
        .cloned()
        .collect();
    pin_repo_path(&args, repo_root)
}

/// Replaces whatever repo path was given with the repo's root, which is absolute:
/// a relative one would be read against a directory the copy does not start in.
fn pin_repo_path(args: &[String], repo_root: &str) -> Vec<String> {
    let without_long = without_option(args, "--repo-path");
    let mut pinned = without_option(&without_long, "-R");
    pinned.push("--repo-path".into());
    pinned.push(repo_root.into());
    pinned
}

/// The arguments without one option and its value, in either spelling:
/// `--name value` or `--name=value`, and `-Nvalue` for a short one.
fn without_option(args: &[String], name: &str) -> Vec<String> {
    let joined = if name.starts_with("--") {
        format!("{name}=")
    } else {
        name.to_string()
    };
    let mut kept = Vec::new();
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if arg == name {
            skip_next = true;
            continue;
        }
        if !arg.starts_with(&joined) {
            kept.push(arg.clone());
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn a_pull_request_number_may_be_pasted_with_its_hash() {
        assert_eq!(read_pull_request_number(Some(&"412".to_string())), Ok(412));
        assert_eq!(read_pull_request_number(Some(&"#412".to_string())), Ok(412));
    }

    #[test]
    fn a_run_id_may_be_pasted_as_its_url() {
        let url = "https://github.com/acme/widgets/actions/runs/12345678901/job/987?pr=1";
        assert_eq!(
            read_run_id(Some(&"12345678901".to_string())),
            Ok(12345678901)
        );
        assert_eq!(read_run_id(Some(&url.to_string())), Ok(12345678901));
        assert!(read_run_id(Some(&"#204".to_string())).is_err());
        assert!(read_run_id(Some(&" ".to_string())).is_err());
    }

    #[test]
    fn anything_that_is_not_a_number_is_named_before_gh_is_looked_for() {
        assert!(read_pull_request_number(Some(&"abc".to_string())).is_err());
        assert!(read_pull_request_number(Some(&"0".to_string())).is_err());
        assert!(read_pull_request_number(Some(&"-3".to_string())).is_err());
        assert!(read_pull_request_number(None).is_err());
    }

    #[test]
    fn an_option_is_only_offered_by_the_verbs_that_act_on_it() {
        // --json reaches a verdict, so only the two verbs that reach one take it.
        assert!(Cli::try_parse_from(["deplyd", "status", "--json"]).is_ok());
        assert!(Cli::try_parse_from(["deplyd", "watch", "--json"]).is_ok());
        assert!(Cli::try_parse_from(["deplyd", "config", "--json"]).is_err());
        assert!(Cli::try_parse_from(["deplyd", "list", "authors", "--json"]).is_err());

        // --force only rewrites the file that config init writes.
        assert!(Cli::try_parse_from(["deplyd", "config", "init", "--force"]).is_ok());
        assert!(Cli::try_parse_from(["deplyd", "config", "--force"]).is_err());
        assert!(Cli::try_parse_from(["deplyd", "status", "--force"]).is_err());

        // Paging belongs to a listing, not to a question about one repo.
        assert!(Cli::try_parse_from(["deplyd", "status", "-T", "5"]).is_ok());
        assert!(Cli::try_parse_from(["deplyd", "config", "-T", "5"]).is_err());

        // A watch reports every change, so there is nothing to page.
        assert!(Cli::try_parse_from(["deplyd", "watch", "-T", "5"]).is_err());
        assert!(Cli::try_parse_from(["deplyd", "watch", "-S", "5"]).is_err());

        // Of the listings only runs narrows to an environment, and none to an author.
        let runs = Cli::try_parse_from(["deplyd", "list", "runs", "-E", "prod"]).expect("runs");
        assert_eq!(runs.command.options().environment.as_deref(), Some("prod"));
        for line in [
            &["deplyd", "list", "authors", "-E", "prod"][..],
            &["deplyd", "list", "environments", "-E", "prod"],
            &["deplyd", "list", "runs", "-A", "Ada"],
            &["deplyd", "list", "runs", "--anyone"],
        ] {
            assert!(Cli::try_parse_from(line).is_err(), "{line:?}");
        }
    }

    #[test]
    fn the_gathered_options_carry_what_the_verb_was_given() {
        let parsed = Cli::try_parse_from(["deplyd", "status", "-E", "prod", "-T", "3", "-J"])
            .expect("documented shape");
        let options = parsed.command.options();
        assert_eq!(options.environment.as_deref(), Some("prod"));
        assert_eq!(options.take, Some(3));
        assert!(options.json);
        assert!(!options.force);

        // A verb that never offers an option still reports its default.
        let listing = Cli::try_parse_from(["deplyd", "list", "authors"]).expect("list authors");
        let options = listing.command.options();
        assert_eq!(options.take, None);
        assert!(!options.json);
    }

    #[test]
    fn what_boot_remembers_can_be_found_and_stopped_again() {
        let given: Vec<String> = ["watch", "-E", "production", "--at-login"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let kept = args_for_startup(&given, "/repo");

        assert!(
            !kept.iter().any(|arg| arg == "--at-login"),
            "or every boot would register another one: {kept:?}"
        );
        assert!(
            kept.iter().any(|arg| arg == "--background"),
            "without it boot starts a watch with no record, which nothing can              list or stop: {kept:?}"
        );
        assert!(kept.iter().any(|arg| arg == "--repo-path"), "{kept:?}");
        assert!(kept.iter().any(|arg| arg == "/repo"), "{kept:?}");

        // What it was asked to watch survives.
        assert!(kept.iter().any(|arg| arg == "production"), "{kept:?}");
    }

    #[test]
    fn a_watcher_runs_what_boot_remembers_without_starting_another() {
        let given: Vec<String> = ["watch", "-E", "production", "--at-login"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let remembered = args_for_startup(&given, "/repo");
        let run = args_for_watcher(&remembered, "/repo");

        assert!(
            !run.iter()
                .any(|arg| arg == "--background" || arg == "--at-login"),
            "or the watcher detaches yet again: {run:?}"
        );
        assert_eq!(
            run.iter().filter(|a| a.as_str() == "--repo-path").count(),
            1,
            "{run:?}"
        );
        assert!(run.iter().any(|arg| arg == "/repo"), "{run:?}");
        assert!(run.iter().any(|arg| arg == "production"), "{run:?}");
    }

    #[test]
    fn a_watch_at_boot_does_not_register_itself_again() {
        let given: Vec<String> = ["watch", "--anyone", "--at-boot"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let kept = args_for_startup(&given, "/repo");
        assert!(!kept.iter().any(|arg| arg == "--at-boot"), "{kept:?}");
        assert!(kept.iter().any(|arg| arg == "--background"), "{kept:?}");

        let run = args_for_watcher(&kept, "/repo");
        assert!(!run.iter().any(|arg| arg == "--background"), "{run:?}");

        let asked = Cli::try_parse_from(["deplyd", "watch", "--at-boot"]).expect("shape");
        assert!(should_detach(&asked.command), "it implies the background");
        assert!(
            Cli::try_parse_from(["deplyd", "watch", "--at-boot", "--at-login"]).is_err(),
            "one or the other"
        );
        assert!(
            Cli::try_parse_from(["deplyd", "watch", "--at-startup"]).is_err(),
            "the old name is gone"
        );
    }

    #[test]
    fn boot_does_not_inherit_one_run_s_identity() {
        // --watcher-id names a single run. Replayed at boot it would stamp a
        // record made months ago, so the new watcher would be invisible.
        let given: Vec<String> = ["watch", "--watcher-id", "abc123", "--at-login"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let kept = args_for_startup(&given, "/repo");

        assert!(
            !kept.iter().any(|arg| arg == "--watcher-id"),
            "the flag must go: {kept:?}"
        );
        assert!(
            !kept.iter().any(|arg| arg == "abc123"),
            "and its value with it, or clap reads it as something else: {kept:?}"
        );
        assert!(kept.iter().any(|arg| arg == "--background"), "{kept:?}");
    }

    #[test]
    fn boot_does_not_repeat_what_was_already_given() {
        let given: Vec<String> = ["watch", "-B", "--repo-path", "/elsewhere"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let kept = args_for_startup(&given, "/repo");

        assert_eq!(
            kept.iter().filter(|a| a.as_str() == "--repo-path").count(),
            1,
            "two of them and clap takes the wrong one: {kept:?}"
        );
        assert!(
            !kept.iter().any(|arg| arg == "--background"),
            "-B is already the same thing: {kept:?}"
        );
        assert!(kept.iter().any(|arg| arg == "/repo"), "{kept:?}");
        assert!(!kept.iter().any(|arg| arg == "/elsewhere"), "{kept:?}");
    }

    #[test]
    fn a_short_repo_path_is_pinned_once() {
        for given in [
            vec!["watch", "-R", "../app", "--at-login"],
            vec!["watch", "-R../app", "--at-login"],
        ] {
            let given: Vec<String> = given.iter().map(|s| s.to_string()).collect();
            let kept = args_for_startup(&given, "/repo");

            assert!(!kept.iter().any(|arg| arg.starts_with("-R")), "{kept:?}");
            assert!(!kept.iter().any(|arg| arg.contains("../app")), "{kept:?}");
            assert!(kept.iter().any(|arg| arg == "/repo"), "{kept:?}");
        }
    }

    #[test]
    fn a_repo_path_given_with_an_equals_sign_is_pinned_once() {
        let given: Vec<String> = [
            "watch",
            "--repo-path=../app",
            "--watcher-id=abc123",
            "--at-login",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let remembered = args_for_startup(&given, "/repo");
        let run = args_for_watcher(&remembered, "/repo");

        for args in [&remembered, &run] {
            assert_eq!(
                args.iter().filter(|a| a.starts_with("--repo-path")).count(),
                1,
                "{args:?}"
            );
            assert!(!args.iter().any(|arg| arg.contains("../app")), "{args:?}");
            assert!(!args.iter().any(|arg| arg.contains("abc123")), "{args:?}");
            assert!(args.iter().any(|arg| arg == "/repo"), "{args:?}");

            let line = std::iter::once("deplyd".to_string()).chain(args.iter().cloned());
            assert!(Cli::try_parse_from(line).is_ok(), "clap refuses {args:?}");
        }
    }

    #[test]
    fn a_watcher_never_asks_for_another_watcher() {
        // The child is started with the same line minus the flags, but the id
        // settles it: whatever survives, a copy that knows its own name must not
        // spawn a third. Getting this wrong is deplyd starting deplyd for ever.
        let asked = Cli::try_parse_from(["deplyd", "watch", "--background"]).expect("shape");
        assert!(should_detach(&asked.command), "the one you typed");

        let child =
            Cli::try_parse_from(["deplyd", "watch", "--watcher-id", "abc123"]).expect("shape");
        assert!(!should_detach(&child.command), "the one it started");

        // Even carrying the flags it was started from.
        let confused = Cli::try_parse_from([
            "deplyd",
            "watch",
            "--background",
            "--at-login",
            "--watcher-id",
            "abc123",
        ])
        .expect("shape");
        assert!(
            !should_detach(&confused.command),
            "the id has to win over the flags, or the flags spawn for ever"
        );

        // And --at-login alone still detaches: it implies the background.
        let booted = Cli::try_parse_from(["deplyd", "watch", "--at-login"]).expect("shape");
        assert!(should_detach(&booted.command));

        // Nothing else detaches, whatever it is given.
        let plain = Cli::try_parse_from(["deplyd", "status"]).expect("shape");
        assert!(!should_detach(&plain.command));
    }

    #[test]
    fn the_command_line_parses_the_documented_shapes() {
        let parsed =
            Cli::try_parse_from(["deplyd", "status", "pr", "412", "-E", "production", "-J"])
                .expect("documented shape");
        assert_eq!(parsed.command.name(), "status pr");

        // watch takes its how-often flags on either side of the change.
        let watching = Cli::try_parse_from(["deplyd", "watch", "pr", "412", "--for", "2h"])
            .expect("documented shape");
        let Command::Watch {
            action: Some(WatchAction::Pr { number }),
            duration,
            ..
        } = watching.command
        else {
            panic!("watch pr should parse");
        };
        assert_eq!(number.as_deref(), Some("412"));
        assert_eq!(duration.as_deref(), Some("2h"));

        // Watching and managing a watcher are the same verb now.
        for (line, name) in [
            (vec!["deplyd", "watch", "stop", "abc"], "watch stop"),
            (vec!["deplyd", "watch", "restart"], "watch restart"),
            (vec!["deplyd", "watch", "start", "abc"], "watch start"),
            (vec!["deplyd", "watch", "run", "abc"], "watch start"),
            (vec!["deplyd", "watch", "log", "abc"], "watch log"),
            (
                vec!["deplyd", "watch", "startup", "run", "abc"],
                "watch startup run",
            ),
            (vec!["deplyd", "list", "watchers"], "list watchers"),
            (vec!["deplyd", "list", "hooks"], "list hooks"),
        ] {
            let parsed = Cli::try_parse_from(&line).unwrap_or_else(|e| panic!("{line:?}: {e}"));
            assert_eq!(parsed.command.name(), name, "{line:?}");
        }

        // And the spellings they replaced are gone.
        assert!(Cli::try_parse_from(["deplyd", "watchers"]).is_err());
        assert!(Cli::try_parse_from(["deplyd", "startup"]).is_err());
        assert!(Cli::try_parse_from(["deplyd", "watch", "startup", "disable", "abc"]).is_err());

        // Commands shorten while they stay unambiguous, at both levels.
        let short = Cli::try_parse_from(["deplyd", "li", "env"]).expect("list env should infer");
        assert_eq!(short.command.name(), "list environments");

        // The old flat spellings are gone rather than quietly still working.
        assert!(Cli::try_parse_from(["deplyd", "pr", "412"]).is_err());
        assert!(Cli::try_parse_from(["deplyd", "init"]).is_err());

        // And a bare command line is the same missing-subcommand error as a
        // bare `list`, rather than a help page of its own.
        let bare = Cli::try_parse_from(["deplyd"]).expect_err("a verb is required");
        assert_eq!(bare.kind(), clap::error::ErrorKind::MissingSubcommand);
        assert_eq!(
            Cli::try_parse_from(["deplyd", "list"])
                .expect_err("list needs one")
                .kind(),
            bare.kind(),
            "both should be the same kind of mistake"
        );

        // And a range is enforced rather than accepted and ignored.
        assert!(Cli::try_parse_from(["deplyd", "status", "-T", "0"]).is_err());
        assert!(Cli::try_parse_from(["deplyd", "status", "-T", "2000"]).is_err());
    }
}
