//! `deplyd config`: what Deplyd read, and from where.

use crate::terminal::LABEL;
use crate::terminal::ROW;
use crate::terminal::{self, ACCENT, DIM, WARN};
use anstream::println;
use deplyd_core::command_context::Context;

/// `config`: what detection concluded, so it can be checked before being trusted.
pub fn config(context: &Context) {
    let workflows: Vec<_> = context.environment_facts().collect();
    let needing_log = workflows.iter().filter(|fact| fact.needs_log()).count();

    let selected = if context.environment.is_empty() {
        "none".to_string()
    } else {
        terminal::clean(&context.environment)
    };
    let environments = if context.environments.len() > 1 {
        let all = terminal::clean(&context.environments.join(", "));
        format!("  {DIM}(of {all}){DIM:#}")
    } else {
        String::new()
    };

    println!();
    println!("{:<LABEL$} {}", "Repo", shown_path(&context.repo_root));
    println!("{:<LABEL$} {selected}{environments}", "Environment");
    println!(
        "{:<LABEL$} {}",
        "Author",
        context.author.as_deref().unwrap_or("everyone")
    );
    println!();
    println!("{ACCENT}Deploy workflows ({}){ACCENT:#}", workflows.len());

    let mut groups: Vec<(String, Vec<&str>)> = Vec::new();
    for fact in &workflows {
        let scope = if fact.working_directories.is_empty() {
            "(no scope)".to_string()
        } else {
            fact.working_directories.join(", ")
        };
        match groups.iter_mut().find(|(name, _)| *name == scope) {
            Some((_, files)) => files.push(&fact.file),
            None => groups.push((scope, vec![&fact.file])),
        }
    }
    groups.sort_by(|a, b| b.0.cmp(&a.0));

    for (scope, files) in groups {
        for (index, file) in files.iter().enumerate() {
            let shown = if index == 0 { scope.as_str() } else { "" };
            println!(
                "  {:<ROW$} {}",
                terminal::clean(shown),
                terminal::clean(file)
            );
        }
    }

    if !context.deployment_environments.is_empty() {
        println!();
        println!(
            "{ACCENT}Deployments outside Actions ({}){ACCENT:#}",
            context.deployment_environments.len()
        );
        for name in &context.deployment_environments {
            let label = terminal::clean(&deplyd_core::targets::deployment_label(name));
            println!("  {label:<ROW$} {}", terminal::clean(name));
        }
    }

    let scopes = context
        .overrides
        .as_ref()
        .map(|overrides| &overrides.scopes)
        .filter(|scopes| !scopes.is_empty());
    if let Some(scopes) = scopes {
        println!();
        println!("{ACCENT}Scopes set by hand{ACCENT:#}");
        for (label, paths) in scopes {
            let covers = if paths.is_empty() {
                "everything".to_string()
            } else {
                terminal::clean(&paths.join(", "))
            };
            println!("  {:<ROW$} {covers}", terminal::clean(label));
        }
    }

    let commit_source = if needing_log == 0 {
        "the run's own ref".to_string()
    } else if needing_log == workflows.len() {
        "the run log (the workflows deploy a branch input or call other workflows)".to_string()
    } else {
        format!(
            "the run log for {needing_log} of {}, the run's own ref for the rest",
            workflows.len()
        )
    };

    println!();
    println!("{ACCENT}Auto-configuration{ACCENT:#}");
    println!("  {:<ROW$} {commit_source}", "commit from");
    println!(
        "  {:<ROW$} {}",
        "ignored jobs",
        terminal::clean(&context.ignore_jobs.join(", "))
    );
    println!(
        "  {:<ROW$} {} runs per workflow",
        "look back", context.look_back
    );
    if !context.target_jobs.is_empty() {
        println!(
            "  {:<ROW$} {}",
            "target jobs",
            terminal::clean(&context.target_jobs.join(", "))
        );
    }
    let sync_branches = if context.sync_branches().is_empty() {
        "none".to_string()
    } else {
        terminal::clean(&context.sync_branches().join(", "))
    };
    println!("  {:<ROW$} {sync_branches}", "sync branches");
    let grouped = if context.group_merged_commits() {
        "on"
    } else {
        "off"
    };
    println!("  {:<ROW$} {grouped}", "group merges");

    println!();
    if context.overrides.is_some() {
        let path = &context.override_location.path;
        let where_it_is = if context.override_location.shared {
            "in the repo"
        } else {
            "beside deplyd"
        };
        println!(
            "{:<LABEL$} {}  {DIM}({where_it_is}){DIM:#}",
            "Overrides",
            terminal::link(&shown_path(path), &terminal::file_url(path))
        );
    } else {
        println!(
            "{:<LABEL$} none  {DIM}deplyd config init writes the above to a file you can correct{DIM:#}",
            "Overrides"
        );
    }

    // A workflow that could not be read must not silently vanish: a missing deploy
    // workflow looks exactly like a repository that does not deploy.
    if !context.unreadable.is_empty() {
        println!();
        let mut label = "Unreadable";
        for (file, error) in &context.unreadable {
            println!(
                "{WARN}{label:<LABEL$} {}: {}{WARN:#}",
                terminal::clean(file),
                terminal::clean(&error.to_string())
            );
            label = "";
        }
        println!(
            "{DIM}{:<LABEL$} These could not be parsed. Set scopes and environments in .deplyd.json to cover them.{DIM:#}",
            ""
        );
    }

    // Same reasoning: a deploy workflow no environment claims is never reported on.
    let unclaimed = context.unclaimed_deploy_workflows();
    if !unclaimed.is_empty() {
        println!();
        let mut label = "Unclaimed";
        for index in unclaimed {
            println!(
                "{WARN}{label:<LABEL$} {}{WARN:#}",
                terminal::clean(&context.facts[index].file)
            );
            label = "";
        }
        println!(
            "{DIM}{:<LABEL$} Name the environment in the file name, a job's environment, or .deplyd.json.{DIM:#}",
            ""
        );
    }
    println!();
}

/// A path with the platform's own separators, since git reports forward slashes.
fn shown_path(path: &std::path::Path) -> String {
    let text = path.display().to_string();
    if cfg!(windows) {
        return text.replace('/', "\\");
    }
    text
}
