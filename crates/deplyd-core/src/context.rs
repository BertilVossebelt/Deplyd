//! Everything a command needs to know, worked out once.

use std::path::{Path, PathBuf};

use regex::{Regex, RegexBuilder};

use crate::detect::{DEFAULT_IGNORE_JOBS, WorkflowFacts, facts_from_str, segments};
use crate::github::{DEFAULT_LOOK_BACK, MOST_LOOK_BACK};
use crate::settings::{Override, OverrideLocation, Settings, VersionCheck, override_location};
use crate::yaml::YamlError;

/// Folded so `production-api` and `production-web` both answer to `-E production`.
pub const ENVIRONMENT_ALIASES: &[(&str, &[&str])] = &[
    ("production", &["production", "prod", "prd", "live"]),
    ("staging", &["staging", "stage", "stg"]),
    ("acceptance", &["acceptance", "accept", "uat"]),
    ("test", &["test", "qa"]),
    ("development", &["development", "develop", "dev"]),
    ("preview", &["preview", "sandbox"]),
];

/// Words a workflow name may glue an environment to, as in `deployprod`.
const GLUED_TO_ALIASES: &[&str] = &["deploy", "release", "publish", "ship"];

/// `cd` as a whole word, so `cd.yml` and `ci-cd.yml` match but `cdn-purge` does not.
pub const DEFAULT_DEPLOY_PATTERN: &str = r"\b(deploy|release|publish|ship)|\bcd\b";

#[derive(Debug)]
pub enum ContextError {
    NoWorkflowDirectory(PathBuf),
    NoDeployWorkflows {
        pattern: String,
        looked_at: usize,
    },
    UnreadableWorkflow {
        file: String,
        error: YamlError,
    },
    BadDeployPattern {
        pattern: String,
        reason: String,
    },
    UnreadableOverride {
        path: PathBuf,
        reason: String,
    },
    UnknownEnvironment {
        requested: String,
        detected: Vec<String>,
        from_settings: bool,
    },
    AmbiguousEnvironment {
        requested: String,
        matched: Vec<String>,
    },
}

impl std::fmt::Display for ContextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ContextError::NoWorkflowDirectory(path) => {
                write!(f, "no .github/workflows found in {}", path.display())
            }
            ContextError::NoDeployWorkflows { pattern, looked_at } => write!(
                f,
                "no deploy workflows found among {looked_at}; searched names for /{pattern}/ \
                 and no job declares an environment"
            ),
            ContextError::UnreadableWorkflow { file, error } => {
                write!(f, "{file}: {error}")
            }
            ContextError::UnreadableOverride { path, reason } => {
                write!(f, "{} could not be read: {reason}", path.display())
            }
            ContextError::BadDeployPattern { pattern, reason } => {
                write!(
                    f,
                    "deployPattern /{pattern}/ is not a valid regex: {reason}"
                )
            }
            ContextError::UnknownEnvironment { requested, .. } => {
                write!(f, "unknown environment '{requested}'")
            }
            ContextError::AmbiguousEnvironment { requested, matched } => write!(
                f,
                "ambiguous environment '{requested}': matches {}",
                matched.join(", ")
            ),
        }
    }
}

impl std::error::Error for ContextError {}

pub struct Context {
    pub repo_root: PathBuf,
    /// Who the report is about. None is everyone, which is not the same as an
    /// empty name: that one matches everyone and calls it yours.
    pub author: Option<String>,
    pub settings: Settings,
    pub overrides: Option<Override>,
    pub override_location: OverrideLocation,
    /// Every workflow in `.github/workflows`, readable or not.
    pub facts: Vec<WorkflowFacts>,
    /// Unreadable ones, so the report can name them rather than drop them.
    pub unreadable: Vec<(String, YamlError)>,
    pub deploy_pattern: String,
    /// Workflows that deploy.
    pub deploy_workflows: Vec<usize>,
    pub ignore_jobs: Vec<String>,
    /// Job names the override file insists are targets, evidence or not.
    pub target_jobs: Vec<String>,
    pub environments: Vec<String>,
    /// The chosen environment, empty when the repository names none.
    pub environment: String,
    /// The workflows for the chosen environment.
    pub environment_workflows: Vec<usize>,
    /// When choosing an environment narrowed nothing, runs must be matched another
    /// way.
    pub narrowed_by_name: bool,
    /// GitHub Deployment environments that deploy outside Actions, read as runs.
    pub deployment_environments: Vec<String>,
    /// How many runs of each deploy workflow to read.
    pub look_back: u32,
}

impl Context {
    /// Reads the repository's workflows and works out what deploys.
    pub fn build(
        repo_root: &Path,
        author: Option<String>,
        settings: Settings,
    ) -> Result<Self, ContextError> {
        Self::build_with_deployments(repo_root, author, settings, Vec::new())
    }

    /// The same, with deployment environments found on GitHub. A repository that
    /// deploys only that way, through Vercel for one, needs no deploy workflow.
    pub fn build_with_deployments(
        repo_root: &Path,
        author: Option<String>,
        settings: Settings,
        found: Vec<String>,
    ) -> Result<Self, ContextError> {
        let location = override_location(repo_root);
        let overrides =
            Override::load(&location.path).map_err(|reason| ContextError::UnreadableOverride {
                path: location.path.clone(),
                reason,
            })?;

        let mut deployment_environments = found;
        let configured = overrides
            .as_ref()
            .map(|o| o.deployments.clone())
            .unwrap_or_default();
        for name in configured {
            if !deployment_environments.contains(&name) {
                deployment_environments.push(name);
            }
        }

        let directory = repo_root.join(".github/workflows");
        if !directory.is_dir() && deployment_environments.is_empty() {
            return Err(ContextError::NoWorkflowDirectory(repo_root.to_path_buf()));
        }

        let mut facts = Vec::new();
        let mut unreadable = Vec::new();
        let mut files: Vec<PathBuf> = std::fs::read_dir(&directory)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .is_some_and(|extension| extension == "yml" || extension == "yaml")
            })
            .collect();
        files.sort();

        for path in files {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let text = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(error) => {
                    let unread = YamlError {
                        line: 0,
                        reason: format!("could not be read: {error}"),
                        text: String::new(),
                    };
                    unreadable.push((name, unread));
                    continue;
                }
            };
            match facts_from_str(&name, &text) {
                Ok(fact) => facts.push(fact),
                // Must not silently vanish: a missing deploy workflow looks exactly
                // like a repo that does not deploy, and the advice differs.
                Err(error) => unreadable.push((name, error)),
            }
        }

        let deploy_pattern = overrides
            .as_ref()
            .and_then(|o| o.deploy_pattern.clone())
            .unwrap_or_else(|| DEFAULT_DEPLOY_PATTERN.to_string());

        let matcher = RegexBuilder::new(&deploy_pattern)
            .case_insensitive(true)
            .build()
            .map_err(|error| ContextError::BadDeployPattern {
                pattern: deploy_pattern.clone(),
                reason: error.to_string(),
            })?;

        let mut deploy_workflows: Vec<usize> = facts
            .iter()
            .enumerate()
            .filter(|(_, fact)| names_a_deploy(&matcher, fact))
            .map(|(index, _)| index)
            .collect();

        if deploy_workflows.is_empty() {
            // Nothing matched by name, so fall back to GitHub's own marker for
            // shipping: a job that declares an environment.
            deploy_workflows = facts
                .iter()
                .enumerate()
                .filter(|(_, fact)| !fact.declared_environments.is_empty())
                .map(|(index, _)| index)
                .collect();
        }

        if deploy_workflows.is_empty() {
            // Last resort, reached only when deplyd would otherwise refuse to run.
            deploy_workflows = facts
                .iter()
                .enumerate()
                .filter(|(_, fact)| fact.deploys_by_action)
                .map(|(index, _)| index)
                .collect();
        }

        if deploy_workflows.is_empty() && deployment_environments.is_empty() {
            return Err(ContextError::NoDeployWorkflows {
                pattern: deploy_pattern,
                looked_at: facts.len() + unreadable.len(),
            });
        }

        let ignore_jobs = overrides
            .as_ref()
            .filter(|o| !o.ignore_jobs.is_empty())
            .map(|o| o.ignore_jobs.clone())
            .unwrap_or_else(|| {
                DEFAULT_IGNORE_JOBS
                    .iter()
                    .map(|word| (*word).to_string())
                    .collect()
            });

        let target_jobs = overrides
            .as_ref()
            .map(|o| o.target_jobs.clone())
            .unwrap_or_default();

        let look_back = overrides
            .as_ref()
            .and_then(|o| o.look_back)
            .unwrap_or(DEFAULT_LOOK_BACK)
            .clamp(1, MOST_LOOK_BACK);

        let mut context = Self {
            repo_root: repo_root.to_path_buf(),
            author,
            settings,
            overrides,
            override_location: location,
            facts,
            unreadable,
            deploy_pattern,
            environment_workflows: deploy_workflows.clone(),
            deploy_workflows,
            ignore_jobs,
            target_jobs,
            environments: Vec::new(),
            environment: String::new(),
            narrowed_by_name: false,
            deployment_environments,
            look_back,
        };

        context.environments = context.detect_environments();
        Ok(context)
    }

    pub fn deploy_facts(&self) -> impl Iterator<Item = &WorkflowFacts> {
        self.deploy_workflows
            .iter()
            .map(|index| &self.facts[*index])
    }

    pub fn environment_facts(&self) -> impl Iterator<Item = &WorkflowFacts> {
        self.environment_workflows
            .iter()
            .map(|index| &self.facts[*index])
    }

    /// Three sources, merged, all limited to workflows already identified as deploys.
    fn detect_environments(&self) -> Vec<String> {
        if let Some(overrides) = &self.overrides
            && !overrides.environments.is_empty()
        {
            // Names given by hand replace the detected ones entirely.
            return overrides.environments.keys().cloned().collect();
        }

        let mut found: Vec<String> = Vec::new();
        let add = |name: String, found: &mut Vec<String>| {
            if !name.is_empty() && !found.contains(&name) {
                found.push(name);
            }
        };

        // 1. Aliases recognised in the workflow file name or title.
        for (canonical, aliases) in ENVIRONMENT_ALIASES {
            let hit = self
                .deploy_facts()
                .any(|fact| names_an_alias(&workflow_words(fact), aliases));
            if hit {
                add((*canonical).to_string(), &mut found);
            }
        }

        // 2. What the jobs declare, folded so production-api and production-web both
        //    land on production; anything unrecognised keeps its own name.
        for fact in self.deploy_facts() {
            for declared in &fact.declared_environments {
                add(resolve_alias(declared), &mut found);
            }
        }

        // 3. Options of a workflow_dispatch choice input naming the environment.
        for fact in self.deploy_facts() {
            for option in &fact.input_environments {
                add(option.clone(), &mut found);
            }
        }

        // 4. What deployments outside Actions name, by the part before the project.
        for name in &self.deployment_environments {
            let (kind, _) = split_deployment_environment(name);
            add(resolve_alias(kind), &mut found);
        }

        found.sort();
        found
    }

    /// Chooses the environment to report on, resolving a prefix to a full name.
    pub fn select_environment(&mut self, requested: &str) -> Result<(), ContextError> {
        let mut wanted = requested.to_string();
        let mut from_settings = false;

        if wanted.is_empty()
            && let Some(remembered) = self.settings.environment.clone()
        {
            wanted = remembered;
            from_settings = true;
        }
        if wanted.is_empty() {
            if self.environments.iter().any(|name| name == "production") {
                wanted = "production".to_string();
            } else if let Some(first) = self.environments.first() {
                wanted = first.clone();
            }
        }

        if !wanted.is_empty() && !self.environments.is_empty() {
            // Exact first, as with commands: with both "prod" and "production"
            // present, -E prod names one of them rather than being ambiguous.
            let exact: Vec<String> = self
                .environments
                .iter()
                .filter(|name| *name == &wanted)
                .cloned()
                .collect();

            let matched = if exact.is_empty() {
                self.environments
                    .iter()
                    .filter(|name| name.starts_with(&wanted))
                    .cloned()
                    .collect::<Vec<_>>()
            } else {
                exact
            };

            match matched.len() {
                1 => wanted = matched[0].clone(),
                0 => {
                    return Err(ContextError::UnknownEnvironment {
                        requested: wanted,
                        detected: self.environments.clone(),
                        from_settings,
                    });
                }
                _ => {
                    return Err(ContextError::AmbiguousEnvironment {
                        requested: wanted,
                        matched,
                    });
                }
            }
        }

        self.environment = wanted.clone();
        if !wanted.is_empty() {
            let selected = self.workflows_for_environment(&wanted);
            if !selected.is_empty() {
                self.narrowed_by_name = selected.len() < self.deploy_workflows.len();
                self.environment_workflows = selected;
            }
        }
        Ok(())
    }

    /// Which workflows belong to an environment.
    pub fn workflows_for_environment(&self, name: &str) -> Vec<usize> {
        // An explicit list in .deplyd.json always wins.
        if let Some(overrides) = &self.overrides
            && let Some(entry) = overrides.environments.get(name)
            && !entry.workflows.is_empty()
        {
            let explicit: Vec<usize> = self
                .facts
                .iter()
                .enumerate()
                .filter(|(_, fact)| entry.workflows.contains(&fact.file))
                .map(|(index, _)| index)
                .collect();
            if !explicit.is_empty() {
                return explicit;
            }
        }

        let own_name = [name];
        let aliases: &[&str] = ENVIRONMENT_ALIASES
            .iter()
            .find(|(canonical, _)| *canonical == name)
            .map_or(&own_name, |(_, list)| *list);

        let mut matched: Vec<usize> = self
            .deploy_workflows
            .iter()
            .copied()
            .filter(|index| {
                let fact = &self.facts[*index];
                let by_name = names_an_alias(&workflow_words(fact), aliases);
                let declared = fact
                    .declared_environments
                    .iter()
                    .any(|declared| resolve_alias(declared) == name);
                let by_input = fact.input_environments.iter().any(|option| option == name);
                by_name || declared || by_input
            })
            .collect();

        matched.sort_by_key(|index| self.facts[*index].file.clone());
        matched
    }

    /// The names the deploy jobs declare for the chosen environment, as written.
    /// GitHub files deployments under these, not under the folded name.
    pub fn declared_environment_names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        let declared = self
            .environment_facts()
            .flat_map(|fact| fact.declared_environments.iter())
            .filter(|name| !name.contains("${{") && resolve_alias(name) == self.environment);
        for name in declared {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        names
    }

    /// Deploy workflows that no detected environment claims, so no report covers them.
    pub fn unclaimed_deploy_workflows(&self) -> Vec<usize> {
        // With no environments at all, every deploy workflow is reported.
        if self.environments.is_empty() {
            return Vec::new();
        }

        let claimed: Vec<usize> = self
            .environments
            .iter()
            .flat_map(|name| self.workflows_for_environment(name))
            .collect();
        self.deploy_workflows
            .iter()
            .copied()
            .filter(|index| !claimed.contains(index))
            .collect()
    }

    /// The deployment environments that belong to the chosen environment, or all
    /// of them when none is chosen.
    pub fn deployments_for_environment(&self) -> Vec<String> {
        self.deployment_environments
            .iter()
            .filter(|name| {
                let (kind, _) = split_deployment_environment(name);
                self.environment.is_empty() || resolve_alias(kind) == self.environment
            })
            .cloned()
            .collect()
    }

    /// The scope set by hand for a label, if there is one.
    pub fn scope_override(&self, label: &str) -> Option<Vec<String>> {
        let overrides = self.overrides.as_ref()?;
        overrides
            .scopes
            .iter()
            .find(|(key, _)| key.to_uppercase() == label.to_uppercase())
            .map(|(_, paths)| paths.clone())
    }

    pub fn sync_branches(&self) -> &[String] {
        self.overrides
            .as_ref()
            .map_or(&[], |overrides| overrides.sync_branches.as_slice())
    }

    pub fn group_merged_commits(&self) -> bool {
        self.overrides
            .as_ref()
            .is_some_and(|overrides| overrides.group_merged_commits)
    }

    pub fn version_checks(&self) -> &[VersionCheck] {
        self.overrides
            .as_ref()
            .map_or(&[], |overrides| overrides.verify.as_slice())
    }

    /// The version check for a target in the chosen environment, if one is set.
    pub fn version_check_for(&self, label: &str) -> Option<&VersionCheck> {
        self.version_checks().iter().find(|check| {
            let environment = check.environment.as_deref().unwrap_or(&self.environment);
            let target = check.target.as_deref().unwrap_or(label);
            environment.eq_ignore_ascii_case(&self.environment)
                && target.eq_ignore_ascii_case(label)
        })
    }

    /// "production " or "", for sentences that read the same either way.
    pub fn environment_phrase(&self) -> String {
        if self.environment.is_empty() {
            String::new()
        } else {
            format!("{} ", self.environment)
        }
    }
}

/// Whether a workflow's file or name matches the deploy pattern, as written or
/// split into words, so `auto_deploy.yml` and `autoDeploy` match too.
fn names_a_deploy(matcher: &Regex, facts: &WorkflowFacts) -> bool {
    let written = format!("{} {}", facts.file, facts.name);
    let words = [segments(&facts.file), segments(&facts.name)]
        .concat()
        .join(" ");
    matcher.is_match(&written) || matcher.is_match(&words)
}

/// Splits a deployment environment like "Production – opg-shop" into the kind
/// of environment and what was deployed. Without a dash, both are the whole name.
pub fn split_deployment_environment(name: &str) -> (&str, &str) {
    for dash in [" \u{2013} ", " - "] {
        if let Some((kind, project)) = name.split_once(dash) {
            return (kind.trim(), project.trim());
        }
    }
    (name, name)
}

/// Folds a declared environment name onto its canonical spelling, keeping its own
/// name when it matches nothing known.
pub fn resolve_alias(name: &str) -> String {
    let words = segments(name);
    for (canonical, aliases) in ENVIRONMENT_ALIASES {
        if names_an_alias(&words, aliases) {
            return (*canonical).to_string();
        }
    }
    name.to_lowercase()
}

/// The words of a workflow's file name and title, plus what is left of a word glued
/// to a deploy word, so `deployprod` also gives `prod`.
fn workflow_words(fact: &WorkflowFacts) -> Vec<String> {
    let mut words = segments(&format!("{} {}", fact.file, fact.name));
    let unglued: Vec<String> = words.iter().filter_map(|word| unglue(word)).collect();
    words.extend(unglued);
    words
}

fn unglue(word: &str) -> Option<String> {
    for keyword in GLUED_TO_ALIASES {
        let rest = match word.strip_prefix(keyword) {
            // deploytoprod -> prod
            Some(rest) => rest.strip_prefix("to").unwrap_or(rest),
            None => word.strip_suffix(keyword).unwrap_or_default(),
        };
        if !rest.is_empty() {
            return Some(rest.to_string());
        }
    }
    None
}

/// Whole words only: as substrings, "delivery" named live and "latest" named test.
fn names_an_alias(words: &[String], aliases: &[&str]) -> bool {
    aliases.iter().any(|alias| {
        let wanted = segments(alias);
        !wanted.is_empty()
            && words
                .windows(wanted.len())
                .any(|run| run == wanted.as_slice())
    })
}

#[cfg(test)]
mod deployment_environment_tests {
    use super::{resolve_alias, split_deployment_environment};

    #[test]
    fn a_vercel_environment_splits_into_its_kind_and_project() {
        let (kind, project) = split_deployment_environment("Production \u{2013} opg-shop");
        assert_eq!((kind, project), ("Production", "opg-shop"));
        assert_eq!(resolve_alias(kind), "production");

        // The project part may hold an alias word; only the kind decides.
        let (kind, _) = split_deployment_environment("Preview \u{2013} live-chat");
        assert_eq!(resolve_alias(kind), "preview");

        assert_eq!(
            split_deployment_environment("staging"),
            ("staging", "staging")
        );
    }

    #[test]
    fn an_alias_inside_a_longer_word_is_not_that_environment() {
        assert_eq!(resolve_alias("delivery"), "delivery");
        assert_eq!(resolve_alias("latest"), "latest");
        assert_eq!(resolve_alias("evaluation"), "evaluation");
        assert_eq!(resolve_alias("devops-tools"), "devops-tools");
        assert_eq!(resolve_alias("product"), "product");
    }

    #[test]
    fn an_alias_as_a_word_of_its_own_still_folds() {
        assert_eq!(resolve_alias("production-api"), "production");
        assert_eq!(resolve_alias("prod"), "production");
        assert_eq!(resolve_alias("eu_live"), "production");
        assert_eq!(resolve_alias("Test"), "test");
        assert_eq!(resolve_alias("uatWeb"), "acceptance");
        assert_eq!(resolve_alias("dev"), "development");
    }
}

#[cfg(test)]
mod workflow_name_tests {
    use super::{names_an_alias, segments, unglue};

    #[test]
    fn an_alias_glued_to_a_deploy_word_still_matches() {
        assert_eq!(unglue("deployprod").as_deref(), Some("prod"));
        assert_eq!(unglue("deploytostaging").as_deref(), Some("staging"));
        assert_eq!(unglue("livereleases"), None);
        assert_eq!(unglue("prodrelease").as_deref(), Some("prod"));
        assert_eq!(unglue("deploy"), None);
        assert_eq!(unglue("delivery"), None);
    }

    #[test]
    fn a_workflow_name_matches_an_alias_by_whole_words() {
        let words = segments("deploy-latest.yml Deploy latest");
        assert!(!names_an_alias(&words, &["test", "qa"]));

        let words = segments("deploy-test.yml Deploy test");
        assert!(names_an_alias(&words, &["test", "qa"]));

        // A name of several words matches as a run of them.
        let words = segments("deploy-eu-west.yml Deploy");
        assert!(names_an_alias(&words, &["eu-west"]));
        assert!(!names_an_alias(&words, &["west-eu"]));
    }
}
