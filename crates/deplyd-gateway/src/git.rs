//! The git half of the gateway.
//!
//! The dangerous verbs do not exist, so only arguments need refusing: `config`
//! writes when given two operands, `fetch` deletes when given `--prune`.

use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use super::Denied;

/// Every git subcommand deplyd may run. Widening it takes a diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    RevParse,
    RevList,
    Log,
    Show,
    MergeBase,
    Shortlog,
    Diff,
    Cherry,
    LsFiles,
    /// Reading only; the assigning forms are refused below.
    Config,
    /// The one subcommand that writes, and only to your own remote-tracking refs.
    Fetch,
}

impl Verb {
    /// Every variant, for the self-check. Kept honest by `position`, `VERB_COUNT`
    /// and the self-check's frozen list - four places that must agree.
    pub const ALL: &'static [Verb] = &[
        Verb::RevParse,
        Verb::RevList,
        Verb::Log,
        Verb::Show,
        Verb::MergeBase,
        Verb::Shortlog,
        Verb::Diff,
        Verb::Cherry,
        Verb::LsFiles,
        Verb::Config,
        Verb::Fetch,
    ];

    /// Where a verb sits in [`Verb::ALL`]. Exists for its exhaustiveness: a new
    /// variant is a compile error here.
    const fn position(self) -> usize {
        match self {
            Verb::RevParse => 0,
            Verb::RevList => 1,
            Verb::Log => 2,
            Verb::Show => 3,
            Verb::MergeBase => 4,
            Verb::Shortlog => 5,
            Verb::Diff => 6,
            Verb::Cherry => 7,
            Verb::LsFiles => 8,
            Verb::Config => 9,
            Verb::Fetch => 10,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Verb::RevParse => "rev-parse",
            Verb::RevList => "rev-list",
            Verb::Log => "log",
            Verb::Show => "show",
            Verb::MergeBase => "merge-base",
            Verb::Shortlog => "shortlog",
            Verb::Diff => "diff",
            Verb::Cherry => "cherry",
            Verb::LsFiles => "ls-files",
            Verb::Config => "config",
            Verb::Fetch => "fetch",
        }
    }

    /// How long one command may take before it is stopped. A fetch waits on the
    /// network, so it gets longer.
    pub fn time_allowed(self) -> Duration {
        match self {
            Verb::Fetch => Duration::from_secs(120),
            _ => Duration::from_secs(60),
        }
    }
}

/// Asserted against [`Verb::ALL`] below, so the array and `position` cannot drift.
const VERB_COUNT: usize = 11;

const _: () = {
    assert!(
        Verb::ALL.len() == VERB_COUNT,
        "Verb::ALL and VERB_COUNT disagree: a verb was added or removed without          updating both, and the self-check would compare a stale set."
    );
    // Each verb occupies its own slot; a clash is caught here, not by a reader.
    let mut index = 0;
    while index < VERB_COUNT {
        assert!(
            Verb::ALL[index].position() == index,
            "Verb::ALL is not in the order `position` declares."
        );
        index += 1;
    }
};

/// Options that change what git *is* rather than what it does: `-c alias.x=!sh`
/// reaches a shell, `--exec-path` moves its helpers. Refused by name.
const FORBIDDEN_ANYWHERE: &[&str] = &[
    "-c",
    "--config-env",
    "--exec-path",
    "--upload-pack",
    "--receive-pack",
    "--work-tree",
    "--git-dir",
    "--namespace",
    "--output",
    "--ext-diff",
];

/// Variables a parent shell can set that point git at another repository, give it
/// configuration, or name a program for it to run. Taken out of git's environment.
const INHERITED_GIT_VARIABLES: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_GLOBAL",
    "GIT_CONFIG_SYSTEM",
    "GIT_CONFIG_NOSYSTEM",
    "GIT_EXTERNAL_DIFF",
    "GIT_PAGER",
    "GIT_EDITOR",
    "GIT_EXEC_PATH",
];

/// The same, for variables that come numbered or in families.
const INHERITED_GIT_PREFIXES: &[&str] = &["GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_", "GIT_TRACE"];

/// Argument forms that would write, checked per verb.
fn write_would_occur(verb: Verb, args: &[&str]) -> Option<String> {
    let positional: Vec<&str> = args
        .iter()
        .copied()
        .filter(|a| !a.starts_with('-'))
        .collect();

    match verb {
        Verb::Config => {
            // A second operand is the value being assigned.
            if positional.len() > 1 {
                return Some("git config with a value would write it".into());
            }
            const CONFIG_WRITE_SUBCOMMANDS: &[&str] =
                &["edit", "set", "unset", "rename-section", "remove-section"];
            if let Some(first) = positional.first()
                && CONFIG_WRITE_SUBCOMMANDS.contains(first)
            {
                return Some(format!("git config {first} writes"));
            }
            const CONFIG_WRITES: &[&str] = &[
                "--add",
                "--unset",
                "--unset-all",
                "--replace-all",
                "--edit",
                "-e",
                "--rename-section",
                "--remove-section",
                "--set",
            ];
            for arg in args {
                // Short options bundle, so `-ze` is `-z -e`.
                let bundles_edit =
                    arg.starts_with('-') && !arg.starts_with("--") && arg.contains('e');
                if bundles_edit || names_one_of(arg, CONFIG_WRITES) {
                    return Some(format!("git config {arg} writes"));
                }
            }
            None
        }
        Verb::Fetch => {
            // Allowed by exact spelling: a refspec overwrites local branches and
            // --prune deletes them. The last two keep gc and FETCH_HEAD out of .git.
            const FETCH_ALLOWED: &[&str] = &[
                "origin",
                "--quiet",
                "-q",
                "--no-tags",
                "--no-auto-maintenance",
                "--no-write-fetch-head",
            ];
            for arg in args {
                if !FETCH_ALLOWED.contains(arg) {
                    return Some(format!(
                        "git fetch takes only {}; '{arg}' could rewrite local refs",
                        FETCH_ALLOWED.join(", ")
                    ));
                }
            }
            None
        }
        // No catch-all: a new verb does not compile until classified here.
        Verb::RevParse
        | Verb::RevList
        | Verb::Log
        | Verb::Show
        | Verb::MergeBase
        | Verb::Shortlog
        | Verb::Diff
        | Verb::Cherry
        | Verb::LsFiles => None,
    }
}

/// Whether `arg` names one of `options`. Git takes any unambiguous start of a long
/// option for the whole of it, so `--unset-a` is `--unset-all`.
fn names_one_of(arg: &str, options: &[&str]) -> bool {
    let name = arg.split('=').next().unwrap_or(arg);
    // The bare `--` ends the options and names none of them.
    let long = name.starts_with("--") && name.len() > 2;
    options
        .iter()
        .any(|option| *option == name || (long && option.starts_with(name)))
}

/// A git invocation proven read-only. The only way to run git, and fallible.
#[derive(Debug)]
pub struct ReadOnlyGit {
    verb: Verb,
    args: Vec<String>,
}

impl ReadOnlyGit {
    /// Refuses rather than panics, naming the argument and why.
    pub fn new(verb: Verb, args: &[&str]) -> Result<Self, Denied> {
        // A verb missing from Verb::ALL is invisible to the self-check, so
        // omission fails closed rather than running unchecked.
        if !Verb::ALL.contains(&verb) {
            return Err(Denied::new(
                format!("git {}", verb.as_str()),
                "this verb is not in the audited set and cannot be run",
            ));
        }

        for arg in args {
            let name = arg.split('=').next().unwrap_or(arg);
            if names_one_of(arg, FORBIDDEN_ANYWHERE) {
                return Err(Denied::new(
                    format!("git {} {}", verb.as_str(), args.join(" ")),
                    format!("'{name}' can make git run something this gateway cannot see"),
                ));
            }
        }

        if let Some(reason) = write_would_occur(verb, args) {
            return Err(Denied::new(
                format!("git {} {}", verb.as_str(), args.join(" ")),
                reason,
            ));
        }

        Ok(Self {
            verb,
            args: args.iter().map(|a| (*a).to_string()).collect(),
        })
    }

    pub fn verb(&self) -> Verb {
        self.verb
    }

    /// What would be run, for refusal messages and for tests that never spawn.
    pub fn rendered(&self) -> String {
        if self.args.is_empty() {
            format!("git {}", self.verb.as_str())
        } else {
            format!("git {} {}", self.verb.as_str(), self.args.join(" "))
        }
    }

    pub fn argv(&self) -> Vec<&OsStr> {
        let mut argv: Vec<&OsStr> = vec![OsStr::new(self.verb.as_str())];
        argv.extend(self.args.iter().map(OsStr::new));
        argv
    }

    /// The single place in deplyd that starts a git process. The environment is
    /// pinned: the pager and external-diff hooks both name a program to run.
    #[allow(clippy::disallowed_types)] // the gateway is where spawning is allowed
    pub fn run(&self, cwd: &Path) -> std::io::Result<std::process::Output> {
        let mut command = std::process::Command::new("git");
        let parent = std::env::vars_os().map(|(name, _)| name);
        for name in variables_to_clear(parent) {
            command.env_remove(name);
        }
        command
            .args(self.argv())
            .current_dir(cwd)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_PAGER", "cat")
            .env("GIT_EXTERNAL_DIFF", "")
            .env("GIT_ASKPASS", "")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn()?;

        // Drained on their own threads: a full pipe would block git before it exits.
        let stdout = drain(child.stdout.take());
        let stderr = drain(child.stderr.take());

        let allowed = self.verb.time_allowed();
        let Some(status) = crate::process::wait_or_stop(&mut child, allowed, false)? else {
            let message = format!(
                "git {} did not finish within {}s and was stopped",
                self.verb.as_str(),
                allowed.as_secs()
            );
            return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, message));
        };

        Ok(std::process::Output {
            status,
            stdout: stdout.join().unwrap_or_default(),
            stderr: stderr.join().unwrap_or_default(),
        })
    }
}

/// The variables to take out of git's environment: the fixed list, and those of
/// the parent's that belong to a numbered or family name.
fn variables_to_clear(parent: impl Iterator<Item = OsString>) -> Vec<OsString> {
    let mut names: Vec<OsString> = INHERITED_GIT_VARIABLES.iter().map(OsString::from).collect();
    for name in parent {
        let text = name.to_string_lossy();
        if INHERITED_GIT_PREFIXES
            .iter()
            .any(|prefix| text.starts_with(prefix))
        {
            names.push(name);
        }
    }
    names
}

fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut read = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut read);
        }
        read
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parents_git_variables_are_cleared_and_the_rest_kept() {
        let parent = [
            "GIT_CONFIG_KEY_0",
            "GIT_CONFIG_VALUE_0",
            "GIT_TRACE_PACKET",
            "GIT_CEILING_DIRECTORIES",
            "HOME",
            "SSH_AUTH_SOCK",
            "GIT_SSH_COMMAND",
        ]
        .map(OsString::from);

        let cleared = variables_to_clear(parent.into_iter());
        for name in [
            "GIT_DIR",
            "GIT_CONFIG_PARAMETERS",
            "GIT_CONFIG_KEY_0",
            "GIT_CONFIG_VALUE_0",
            "GIT_TRACE_PACKET",
        ] {
            assert!(
                cleared.contains(&OsString::from(name)),
                "{name} reaches git"
            );
        }
        for name in [
            "GIT_CEILING_DIRECTORIES",
            "HOME",
            "SSH_AUTH_SOCK",
            "GIT_SSH_COMMAND",
        ] {
            assert!(
                !cleared.contains(&OsString::from(name)),
                "{name} was cleared"
            );
        }
    }
}
