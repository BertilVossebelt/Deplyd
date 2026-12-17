//! `deplyd remember`: the defaults Deplyd keeps.

use crate::commands::watch::default::FASTEST_LOOK;
use crate::terminal;
use anstream::println;
use deplyd_core::change_lists::ChangeOrder;
use deplyd_core::settings::Settings;
use std::path::PathBuf;

pub(crate) fn remember(settings: &mut Settings, what: Option<&str>, value: Option<&str>) {
    let usage = [
        "deplyd remember author \"Ada\"".to_string(),
        "deplyd remember environment staging".to_string(),
        "deplyd remember repo <path>".to_string(),
        "deplyd remember every 5m".to_string(),
        "deplyd remember depth 500".to_string(),
        "deplyd remember take 20".to_string(),
        "deplyd remember sort merged".to_string(),
        "deplyd remember author reset".to_string(),
    ];

    let Some(key) = what.map(str::to_lowercase) else {
        terminal::stop("What should be remembered?", &usage);
    };
    let Some(value) = value.filter(|v| !v.trim().is_empty()) else {
        terminal::stop(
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
        "sort" if reset => settings.sort = None,
        "repo" if reset => settings.repo_path = None,
        "author" => settings.author = Some(value.to_string()),
        "environment" => settings.environment = Some(value.to_string()),
        "every" => match deplyd_core::watching::events_between_looks::parse_duration(value) {
            // Refused here as well as at watch time, so a default that could
            // never be used is not quietly written down.
            Some(every) if every >= FASTEST_LOOK => {
                settings.watch_every = Some(every.as_secs() as u32)
            }
            Some(_) => terminal::stop(
                &format!(
                    "Looking every {value} is faster than deplyd will go, {}s is the floor.",
                    FASTEST_LOOK.as_secs()
                ),
                &["deplyd remember every 5m".into()],
            ),
            None => terminal::stop(
                &format!("'{value}' is not a length of time."),
                &["deplyd remember every 5m".into()],
            ),
        },
        "depth" => match value.trim().parse::<u32>() {
            Ok(depth) if depth > 0 => settings.depth = Some(depth),
            _ => terminal::stop(
                &format!("A depth is a whole number of commits, not '{value}'."),
                &["deplyd remember depth 500".into()],
            ),
        },
        "take" => match value.trim().parse::<u32>() {
            Ok(take) if (1..=1000).contains(&take) => settings.take = Some(take),
            _ => terminal::stop(
                &format!("Take is a whole number from 1 to 1000, not '{value}'."),
                &["deplyd remember take 20".into()],
            ),
        },
        "skip" => match value.trim().parse::<u32>() {
            Ok(skip) => settings.skip = Some(skip),
            _ => terminal::stop(
                &format!("Skip is a whole number of changes, not '{value}'."),
                &["deplyd remember skip 10".into()],
            ),
        },
        "sort" => match value.parse::<ChangeOrder>() {
            Ok(order) => settings.sort = Some(order),
            Err(message) => terminal::stop(&message, &["deplyd remember sort merged".into()]),
        },
        "repo" => {
            let path = PathBuf::from(value);
            if !path.is_dir() {
                terminal::stop(
                    &format!("No such directory: {value}"),
                    &["deplyd remember repo <path to a repo>".into()],
                );
            }
            let full = path.canonicalize().unwrap_or(path);
            if !full.join(".git").exists() {
                // A path that cannot work leaves every later run failing here.
                terminal::stop(
                    &format!("Not a git repository: {}", full.display()),
                    &["Point at the root of a clone, the directory holding .git".into()],
                );
            }
            settings.repo_path = Some(without_verbatim_prefix(&full.to_string_lossy()));
        }
        _ => terminal::stop("What should be remembered?", &usage),
    }

    match settings.save() {
        Ok(path) => {
            println!(
                "{}Saved to {}{:#}",
                terminal::OK,
                path.display(),
                terminal::OK
            );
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
            if let Some(order) = settings.sort {
                println!("  sort = {order}");
            }
        }
        Err(error) => terminal::stop(&format!("Could not save settings: {error}"), &[]),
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

/// Writes the settings, or says why it could not. Swallowed, this loses a hook
/// silently: the list on screen would not be the one that runs.
pub(crate) fn save_settings(settings: &Settings) {
    if let Err(error) = settings.save() {
        terminal::stop(
            &format!("Could not write the settings: {error}"),
            &["Nothing was changed.".into()],
        );
    }
}

#[cfg(test)]
#[path = "remember_tests.rs"]
mod tests;
