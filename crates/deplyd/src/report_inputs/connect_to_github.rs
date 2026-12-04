//! Opening GitHub with your token, and stopping when its allowance is spent.

use crate::GITHUB_API;
use crate::commands;
use crate::report_inputs::test_stubs;
use crate::terminal;
use crate::terminal::WebBase;
use deplyd_core::gateway::find_github_token;
use deplyd_core::gateway::github_api_requests::ReadOnlyHttp;
use deplyd_core::git::Repo;
use deplyd_core::github::GitHub;

pub(crate) fn open_github(repo: &Repo) -> (GitHub, (String, String), WebBase) {
    let remote = repo.remote();
    let Some(url) = repo.config(&format!("remote.{remote}.url")) else {
        let message = format!(
            "This repository has no {remote} remote, so there is nothing on GitHub to read."
        );
        let hint = format!("deplyd reads runs and deployments for the repo {remote} points at.");
        terminal::stop(&message, &[hint])
    };

    let web = WebBase(find_github_token::web_base(&url).unwrap_or_default());
    let Some((owner, name)) = find_github_token::parse_remote(&url) else {
        terminal::stop(
            &format!("Could not read an owner and repository out of: {url}"),
            &[format!(
                "deplyd expects {remote} to point at a GitHub repository."
            )],
        )
    };

    // A stubbed GitHub, when one is configured: nothing to authenticate against.
    if let Some(files) = test_stubs::FileTransport::from_environment() {
        return (
            GitHub::new(Box::new(files), owner.clone(), name.clone()),
            (owner, name),
            web,
        );
    }

    let found = match find_github_token::find() {
        Ok(found) => found,
        Err(error) => terminal::stop(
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
        Err(error) => terminal::stop(&error.to_string(), &[]),
    }
}

pub(crate) fn gh_install_hint() -> &'static str {
    if cfg!(windows) {
        "winget install GitHub.cli"
    } else if cfg!(target_os = "macos") {
        "brew install gh"
    } else {
        "see https://github.com/cli/cli#installation"
    }
}

/// Nothing was read, because there was nothing left to read with. Said rather
/// than worked around: retrying is what spent it.
pub(crate) fn stop_for_spent_allowance(wait: std::time::Duration) -> ! {
    terminal::stop(
        "GitHub's hourly allowance is spent, so nothing was read.",
        &[
            format!("It refills in {}.", commands::spell_duration(wait)),
            "deplyd quota shows what is left.".into(),
        ],
    )
}
