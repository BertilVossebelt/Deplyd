//! The command line. A verb says what to do, a flag says how.
//!
//! Options hang off the verbs that use them, so a verb's `--help` lists what it
//! will act on. [`Command::options`] gathers them back up for `main`, filling in
//! the default for anything the verb never offered.

use clap::builder::styling::Styles;
use clap::{Args, Parser, Subcommand};
use deplyd_core::change_lists::ChangeOrder;

use crate::terminal;

/// How many changes a listing shows when nothing says otherwise.
pub const DEFAULT_TAKE: u32 = 10;

/// The help in the same palette as the reports: clap's default is bold and
/// underline only, so the help was the one colourless thing deplyd printed.
fn styles() -> Styles {
    Styles::styled()
        .header(terminal::ACCENT)
        .usage(terminal::ACCENT)
        .literal(terminal::OK)
        .placeholder(terminal::DIM)
        .error(terminal::BAD)
        .valid(terminal::OK)
        .invalid(terminal::WARN)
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
    arg_required_else_help = false,
    disable_help_flag = true
)]
pub struct Cli {
    // Required, so a bare `deplyd` is the same missing-subcommand error as a
    // bare `deplyd list`, worded by the same code. One shape, not two.
    #[command(subcommand)]
    pub command: Command,

    /// Print help
    #[arg(
        short = 'H',
        short_alias = 'h',
        long = "help",
        global = true,
        action = clap::ArgAction::Help
    )]
    help: Option<bool>,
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

    /// Order of the changes: commit (newest commit) or merged (when it landed)
    #[arg(short = 'O', long = "sort", global = true, value_name = "ORDER")]
    pub sort: Option<ChangeOrder>,

    /// List every skipped step, not only how many when there are more than 3
    #[arg(short = 'K', long = "show-skipped", global = true)]
    pub show_skipped: bool,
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
        #[arg(short = 'U', long = "for", global = true, value_name = "DURATION")]
        duration: Option<String>,

        /// How often to look, default 60s
        #[arg(short = 'I', long = "every", global = true, value_name = "DURATION")]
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

    /// Keep a default author, environment, repo, depth, take, skip, sort or every
    Remember {
        /// author, environment, repo, depth, take, skip, sort or every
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
    pub sort: Option<ChangeOrder>,
    pub show_skipped: bool,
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
                sort: page.sort,
                show_skipped: page.show_skipped,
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
