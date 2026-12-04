//! The git questions deplyd asks, each one a read, each through the gateway.

use std::path::{Path, PathBuf};

use crate::gateway::Denied;
use crate::gateway::read_only_git::{ReadOnlyGit, Verb};

const FETCH_OPTIONS: &[&str] = &["--quiet", "--no-auto-maintenance", "--no-write-fetch-head"];

#[derive(Debug)]
pub enum RepoError {
    NotARepository(PathBuf),
    Refused(Denied),
    Io(String),
}

impl std::fmt::Display for RepoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RepoError::NotARepository(path) => {
                write!(f, "not a git repository: {}", path.display())
            }
            RepoError::Refused(denied) => write!(f, "{denied}"),
            RepoError::Io(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for RepoError {}

impl From<Denied> for RepoError {
    fn from(denied: Denied) -> Self {
        RepoError::Refused(denied)
    }
}

/// What one git call printed, and whether it succeeded. Status is kept rather than
/// turned into an error: most of deplyd's questions have "no" as a real answer.
pub struct Output {
    pub stdout: String,
    pub stderr: String,
    pub ok: bool,
    /// None when git was ended by a signal.
    pub code: Option<i32>,
}

impl Output {
    pub fn lines(&self) -> Vec<&str> {
        self.stdout
            .lines()
            .map(str::trim_end)
            .filter(|line| !line.is_empty())
            .collect()
    }

    pub fn first_line(&self) -> Option<&str> {
        self.lines().first().copied()
    }

    pub fn trimmed(&self) -> &str {
        self.stdout.trim()
    }
}

pub struct Repo {
    root: PathBuf,
    /// The remote deplyd reads and fetches: `deplyd.remote` from git config, or origin.
    remote: String,
    /// Costly on a large repository, so once per run.
    fetched: std::cell::Cell<bool>,
    default_branch: std::cell::RefCell<Option<String>>,
    /// Set when a read failed and was handed on as an empty one.
    missed: std::cell::Cell<bool>,
    /// Every failed read so far. Never cleared, so a verdict can see its own misses
    /// without taking them from the next look.
    misses: std::cell::Cell<u32>,
}

impl Repo {
    /// Finds the repository containing `path`, as `git rev-parse --show-toplevel`
    /// reports it.
    pub fn discover(path: &Path) -> Result<Self, RepoError> {
        if !path.exists() {
            return Err(RepoError::NotARepository(path.to_path_buf()));
        }

        let call = ReadOnlyGit::new(Verb::RevParse, &["--show-toplevel"])?;
        let output = call
            .run(path)
            .map_err(|error| RepoError::Io(error.to_string()))?;

        if !output.status.success() {
            return Err(RepoError::NotARepository(path.to_path_buf()));
        }

        let root = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if root.is_empty() {
            return Err(RepoError::NotARepository(path.to_path_buf()));
        }

        let mut repo = Self {
            root: PathBuf::from(root),
            remote: "origin".to_string(),
            fetched: std::cell::Cell::new(false),
            default_branch: std::cell::RefCell::new(None),
            missed: std::cell::Cell::new(false),
            misses: std::cell::Cell::new(0),
        };
        if let Some(remote) = repo.config("deplyd.remote") {
            repo.remote = remote;
        }
        Ok(repo)
    }

    pub fn remote(&self) -> &str {
        &self.remote
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn has_fetched(&self) -> bool {
        self.fetched.get()
    }

    /// Whether a read failed since this was last asked, clearing as it answers. A
    /// failed `git log` arrives as no commits and looks like nothing live.
    pub fn missed_a_read(&self) -> bool {
        self.missed.replace(false)
    }

    /// How many reads have failed so far. Unlike `missed_a_read`, asking does not
    /// reset it.
    pub fn missed_reads(&self) -> u32 {
        self.misses.get()
    }

    pub(crate) fn note_missed_read(&self) {
        self.missed.set(true);
        self.misses.set(self.misses.get() + 1);
    }

    pub fn run(&self, verb: Verb, args: &[&str]) -> Result<Output, RepoError> {
        let call = ReadOnlyGit::new(verb, args)?;
        let output = call
            .run(&self.root)
            .map_err(|error| RepoError::Io(error.to_string()))?;

        Ok(Output {
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            ok: output.status.success(),
            code: output.status.code(),
        })
    }

    /// `git config user.name`, which is who deplyd reports on unless told otherwise.
    pub fn config(&self, key: &str) -> Option<String> {
        let output = self.run(Verb::Config, &[key]).ok()?;
        if !output.ok {
            return None;
        }
        let value = output.trimmed().to_string();
        (!value.is_empty()).then_some(value)
    }

    /// Updates your own remote-tracking refs; nothing is sent. Once per run.
    pub fn fetch_once(&self) -> Result<bool, RepoError> {
        if self.fetched.get() {
            return Ok(false);
        }
        self.fetched.set(true);
        self.run(Verb::Fetch, &self.fetch_args())?;
        Ok(true)
    }

    /// Fetches however many times it is asked. `fetch_once` is for a single run;
    /// a watcher needs the remote's news every time round the loop.
    pub fn fetch_again(&self) -> Result<(), RepoError> {
        self.fetched.set(true);
        self.run(Verb::Fetch, &self.fetch_args())?;
        Ok(())
    }

    fn fetch_args(&self) -> Vec<&str> {
        let mut args = vec![self.remote.as_str()];
        args.extend_from_slice(FETCH_OPTIONS);
        args
    }

    /// Whether a commit is in this clone, fetching once if it is not and we have not
    /// already tried.
    pub fn commit_exists(&self, sha: &str, allow_fetch: bool) -> bool {
        if sha.is_empty() {
            return false;
        }
        let spec = format!("{sha}^{{commit}}");
        let verify = |spec: &str| {
            self.run(Verb::RevParse, &["--verify", "--quiet", spec])
                .map(|output| output.ok)
                .unwrap_or(false)
        };

        if verify(&spec) {
            return true;
        }
        if !allow_fetch || self.fetched.get() {
            return false;
        }
        let _ = self.fetch_once();
        verify(&spec)
    }

    /// The remote's HEAD is not always set: single-branch clones and many CI checkouts
    /// omit it, so the usual names are tried in turn.
    pub fn default_branch(&self) -> Option<String> {
        if let Some(found) = self.default_branch.borrow().as_ref() {
            return Some(found.clone());
        }

        for name in ["HEAD", "main", "master"] {
            let candidate = format!("{}/{name}", self.remote);
            let spec = format!("{candidate}^{{commit}}");
            let found = self
                .run(Verb::RevParse, &["--verify", "--quiet", &spec])
                .map(|output| output.ok)
                .unwrap_or(false);
            if found {
                *self.default_branch.borrow_mut() = Some(candidate.clone());
                return Some(candidate);
            }
        }
        None
    }

    /// Whether `ancestor` is contained in `descendant`. A failed git call answers
    /// false and is noted as a missed read.
    pub fn is_ancestor(&self, ancestor: &str, descendant: &str) -> bool {
        let Ok(output) = self.run(Verb::MergeBase, &["--is-ancestor", ancestor, descendant]) else {
            self.note_missed_read();
            return false;
        };
        // Exit code 1 is the "no"; anything else is git failing to answer.
        if !output.ok && output.code != Some(1) {
            self.note_missed_read();
        }
        output.ok
    }

    /// The files a commit changed, or None when git could not say. `show` prints
    /// nothing for a clean merge, whose combined diff is empty, so a merge is diffed
    /// against its first parent.
    pub fn commit_files(&self, sha: &str) -> Option<Vec<String>> {
        let parents = match self.run(Verb::RevList, &["--parents", "-n", "1", sha]) {
            Ok(output) if output.ok => output,
            _ => {
                self.note_missed_read();
                return None;
            }
        };
        let is_merge = parents.trimmed().split_whitespace().count() > 2;

        let output = if is_merge {
            let first_parent = format!("{sha}^1");
            self.run(Verb::Diff, &["--name-only", &first_parent, sha])
        } else {
            self.run(Verb::Show, &["--name-only", "--format=", sha])
        };

        match output {
            Ok(output) if output.ok => {
                Some(output.lines().into_iter().map(str::to_string).collect())
            }
            _ => {
                self.note_missed_read();
                None
            }
        }
    }

    /// Resolves anything git accepts as a revision - a short sha, a branch, a tag,
    /// HEAD - to a full commit sha.
    pub fn resolve_commit(&self, reference: &str) -> Option<String> {
        if reference.trim().is_empty() {
            return None;
        }
        let spec = format!("{}^{{commit}}", reference.trim());
        let output = self
            .run(Verb::RevParse, &["--verify", "--quiet", &spec])
            .ok()?;
        if !output.ok {
            return None;
        }
        let sha = output.trimmed().to_string();
        (sha.len() == 40).then_some(sha)
    }

    /// The subject line of one commit.
    pub fn subject(&self, sha: &str) -> Option<String> {
        let output = self.run(Verb::Log, &["-1", "--format=%s", sha]).ok()?;
        output.ok.then(|| output.trimmed().to_string())
    }

    /// Authors on a branch, as `shortlog -sn` counts them.
    pub fn authors(&self, branch: &str) -> Vec<(u32, String)> {
        let Ok(output) = self.run(Verb::Shortlog, &["-sn", "--no-merges", branch]) else {
            return Vec::new();
        };

        output
            .lines()
            .into_iter()
            .filter_map(|line| {
                let trimmed = line.trim();
                let (count, name) = trimmed.split_once(char::is_whitespace)?;
                Some((count.trim().parse().ok()?, name.trim().to_string()))
            })
            .collect()
    }

    /// Whether any tracked file lives under this path. A scope read out of a
    /// workflow is only a scope if the repository has it: `working-directory:
    /// artifacts` is somewhere the run downloads into, not where code lives.
    pub fn holds_path(&self, path: &str) -> bool {
        self.run(Verb::LsFiles, &["--", path])
            .map(|output| output.ok && !output.stdout.trim().is_empty())
            .unwrap_or(false)
    }

    /// Whether git tracks a path. Asked rather than assumed: saying something is
    /// committed when it is not is a claim the rest of the tool refuses to make.
    pub fn is_tracked(&self, path: &Path) -> bool {
        let Some(text) = path.to_str() else {
            return false;
        };
        self.run(Verb::LsFiles, &["--error-unmatch", "--", text])
            .map(|output| output.ok)
            .unwrap_or(false)
    }
}
