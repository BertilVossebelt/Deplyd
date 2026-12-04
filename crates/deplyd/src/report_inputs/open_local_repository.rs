//! Opening the repository, and the workflows it deploys with.

use crate::terminal;
use deplyd_core::command_context::{Context, ContextError};
use deplyd_core::gateway::find_github_token;
use deplyd_core::git::Repo;
use deplyd_core::settings::Settings;
use std::path::PathBuf;

pub(crate) fn open_repo(requested: &Option<String>, settings: &Settings) -> Repo {
    let path: PathBuf = requested
        .clone()
        .or_else(|| settings.repo_path.clone())
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    match Repo::discover(&path) {
        Ok(repo) => repo,
        Err(_) => terminal::stop(
            &format!("Not a git repository: {}", path.display()),
            &[
                "Either cd into a repo first, or point at one:".into(),
                "deplyd --repo-path <path to a repo>".into(),
                "deplyd remember repo <path to a repo>".into(),
            ],
        ),
    }
}

/// A repository with no deploy workflow may still deploy, through Vercel for
/// one, which GitHub records as deployments. Asked only once the workflows have
/// nothing to say, so other repositories spend no request on it.
pub(crate) fn build_from_deployments(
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
        .config(&format!("remote.{}.url", repo.remote()))
        .is_some_and(|url| find_github_token::parse_remote(&url).is_some());
    if !no_deploy_workflow || !on_github {
        stop_for_context(&error);
    }

    let (github, _, _) = super::open_github(repo);
    let found = github.deployment_environments();
    if found.is_empty() {
        stop_for_context(&error);
    }
    match Context::build_with_deployments(repo.root(), author, settings, found) {
        Ok(context) => context,
        Err(error) => stop_for_context(&error),
    }
}

pub(crate) fn stop_for_context(error: &ContextError) -> ! {
    match error {
        ContextError::NoWorkflowDirectory(path) => terminal::stop(
            &format!("No .github/workflows found in {}", path.display()),
            &["There is nothing for deplyd to inspect in this repository.".into()],
        ),
        ContextError::NoDeployWorkflows { pattern, .. } => terminal::stop(
            "No deploy workflows found.",
            &[
                format!(
                    "Workflow names were searched for /{pattern}/, and no job declares an environment."
                ),
                "Add .deplyd.json at the repo root with a deployPattern or an explicit environments map.".into(),
                "See https://bertilvossebelt.github.io/Deplyd/correct-configuration/".into(),
            ],
        ),
        ContextError::UnreadableOverride { path, reason } => terminal::stop(
            "Your deplyd settings file could not be read.",
            &[
                path.display().to_string(),
                reason.clone(),
                "Ignoring it would drop the corrections it exists to hold, so deplyd stops.".into(),
                "Fix the JSON, or delete the file to go back to what auto-configuration finds.".into(),
            ],
        ),
        ContextError::BadDeployPattern { pattern, reason } => terminal::stop(
            &format!("deployPattern /{pattern}/ is not a valid regex."),
            &[reason.clone(), "Correct it in .deplyd.json.".into()],
        ),
        ContextError::UnreadableWorkflow { file, error } => terminal::stop(
            &format!("Could not read {file}"),
            &[error.to_string()],
        ),
        ContextError::AmbiguousEnvironment { requested, matched } => terminal::stop(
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
            terminal::stop(&format!("Unknown environment '{requested}'"), &hints)
        }
    }
}
