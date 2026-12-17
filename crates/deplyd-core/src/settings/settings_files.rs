//! Everything deplyd writes, and the corrections it reads. Nothing lands in your
//! working tree unless `.deplyd.json` is already there.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Where deplyd keeps its own files. A binary cannot write beside itself, so this
/// is the platform's config directory; `deplyd check` prints it.
pub fn config_directory() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);

    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));

    base.unwrap_or_else(std::env::temp_dir).join("deplyd")
}

pub fn settings_path() -> PathBuf {
    config_directory().join("deplyd.settings.json")
}

/// Defaults kept by `deplyd remember`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo_path: Option<String>,
    /// Seconds between looks, for `watch`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub watch_every: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depth: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub take: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skip: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort: Option<crate::change_lists::ChangeOrder>,
    /// Scripts to kick when a watcher sees something happen, in the order they
    /// were added. What they do is the user's business.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<String>,
}

impl Settings {
    /// The defaults when the file will not parse. Saving over it is refused then,
    /// so the hooks in it are not wiped; `read` says what is wrong.
    pub fn load() -> Self {
        Self::read(&settings_path()).unwrap_or_default()
    }

    /// The defaults when there is no file, `Err` when one cannot be read or will
    /// not parse.
    pub fn read(path: &Path) -> Result<Self, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => {
                return Err(format!("{} cannot be read: {error}", path.display()));
            }
        };
        serde_json::from_str(&text)
            .map_err(|error| format!("{} does not parse: {error}", path.display()))
    }

    pub fn save(&self) -> std::io::Result<PathBuf> {
        let path = settings_path();
        self.save_to(&path)?;
        Ok(path)
    }

    /// Refuses to write over a file that does not parse.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        Self::read(path).map_err(std::io::Error::other)?;
        let text = pretty_json(self)?;
        crate::gateway::write_own_files::replace_privately(path, text.as_bytes())
    }
}

/// One environment's corrections. An explicit workflow list always wins.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct EnvironmentOverride {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub workflows: Vec<String>,
}

/// `.deplyd.json`. Every key optional; between them they cover what detection
/// misses.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Override {
    /// Matched against workflow file name and `name:` to decide what deploys.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deploy_pattern: Option<String>,
    /// Replaces the detected environment list entirely.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub environments: BTreeMap<String, EnvironmentOverride>,
    /// Substrings of a job name that keep it from being a target. An empty list
    /// ignores nothing; leaving the key out keeps the defaults.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignore_jobs: Option<Vec<String>>,
    /// Substrings of a job name that make it a target with no evidence it ships.
    /// The way back in when detection is too strict, and why it can afford to be.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub target_jobs: Vec<String>,
    /// Which paths a target covers, when its job sets no `working-directory`.
    /// Keyed by the label deplyd reports.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub scopes: BTreeMap<String, Vec<String>>,
    /// Branches that are only merged into each other, like `main` into `staging`.
    /// A pull request from one of them is left out of the change lists. Written
    /// even when empty, so `config init` shows that the key exists.
    pub sync_branches: Vec<String>,
    /// Shows a pull request merged with a merge commit as one row, instead of a row
    /// per commit in it. Written even when off, so `config init` shows it.
    pub group_merged_commits: bool,
    /// Endpoints where a server says which commit it runs.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub verify: Vec<VersionCheck>,
    /// GitHub Deployment environments that deploy outside Actions, like Vercel's
    /// "Production – opg-shop". Their deployments count as deploys too.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub deployments: Vec<String>,
    /// How many runs of each deploy workflow to read, for a target that deploys
    /// less often than the default reaches.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub look_back: Option<u32>,
}

/// One endpoint to ask. Without `environment` or `target` it applies to all of them.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct VersionCheck {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    /// A label as deplyd reports it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub url: String,
    /// A dotted path into a JSON answer, like `build.commit`. Without it the whole
    /// answer is the commit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}

impl Override {
    /// `Ok(None)` when there is no file, `Err` when one will not parse: ignoring
    /// a broken one drops the corrections it exists to hold, silently.
    pub fn load(path: &Path) -> Result<Option<Self>, String> {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Ok(None);
        };
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| error.to_string())
    }
}

/// Where this repository's override lives, and whether it is the shared one.
pub struct OverrideLocation {
    pub path: PathBuf,
    /// True when it is `.deplyd.json` at the repository root: someone put it there
    /// on purpose, and it is the one every teammate sees.
    pub shared: bool,
}

pub fn override_location(repo_root: &Path) -> OverrideLocation {
    let shared = repo_root.join(".deplyd.json");
    if shared.exists() {
        return OverrideLocation {
            path: shared,
            shared: true,
        };
    }
    OverrideLocation {
        path: private_override_path(repo_root),
        shared: false,
    }
}

/// The repository plus a short hash of its path, so two clones sharing a name
/// stay apart. Normalised first, since git and `--repo-path` disagree on slashes.
fn private_override_path(repo_root: &Path) -> PathBuf {
    let mut full = repo_root.to_string_lossy().replace('\\', "/");
    while full.ends_with('/') {
        full.pop();
    }
    if cfg!(windows) {
        full = full.to_lowercase();
    }

    let digest = fnv1a(full.as_bytes());
    let leaf: String = Path::new(&full)
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_else(|| "repo".into())
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();

    config_directory()
        .join("overrides")
        .join(format!("{leaf}-{digest:08x}.json"))
}

fn fnv1a(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in bytes {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// Writes pretty JSON with a trailing newline, and the same bytes everywhere.
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = pretty_json(value)?;
    std::fs::write(path, text)
}

fn pretty_json<T: Serialize>(value: &T) -> std::io::Result<String> {
    let mut text = serde_json::to_string_pretty(value)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    // A line feed, not the platform's: the body is joined with line feeds, so the
    // last byte would be the only difference.
    text.push('\n');
    Ok(text)
}
