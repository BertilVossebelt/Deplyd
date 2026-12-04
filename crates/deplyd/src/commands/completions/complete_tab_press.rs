//! What a tab press completes to.

use crate::command_line::Cli;
use crate::terminal;
use anstream::println;
use deplyd_core::command_context::Context;
use deplyd_core::git::Repo;
use deplyd_core::settings::Settings;

/// Bare names, one per line, for the shell to complete against.
pub(crate) fn complete(repo: &Repo, settings: &Settings, what: Option<&str>) {
    match what {
        Some("environments") => {
            // No author: completion must work before one is configured.
            let Ok(context) = Context::build(repo.root(), None, settings.clone()) else {
                return;
            };
            for name in &context.environments {
                println!("{}", terminal::clean(name));
            }
        }
        Some("authors") => {
            let Some(branch) = repo.default_branch() else {
                return;
            };
            for (_, name) in repo.authors(&branch) {
                println!("{}", terminal::clean(&name));
            }
        }
        _ => {}
    }
}

/// The subcommands a verb offers, hidden ones left out. `path` is the words
/// after the binary name, so an empty one asks the root.
pub(crate) fn visible_children<'a>(path: impl Iterator<Item = &'a str>) -> Vec<String> {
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
