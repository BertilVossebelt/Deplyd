//! `deplyd list environments`.

use crate::terminal::{self, ACCENT, DIM};
use anstream::println;
use deplyd_core::command_context::Context;

/// `environments`: what `-E` accepts, and where each name came from.
pub fn environments(context: &Context) {
    println!();
    if context.environments.is_empty() {
        println!("{ACCENT}No named environments.{ACCENT:#}");
        println!("{DIM}This repo deploys without naming environments, which is fine.{DIM:#}");
        println!(
            "{DIM}Run deplyd with no -E. Name them in .deplyd.json if you want them split.{DIM:#}"
        );
        println!();
        return;
    }

    println!("{ACCENT}Environments{ACCENT:#}");
    let width = context
        .environments
        .iter()
        .map(String::len)
        .max()
        .unwrap_or(0);

    for name in &context.environments {
        let matched = context.workflows_for_environment(name);
        let shown = terminal::clean(name);
        let deployments: Vec<&String> = context
            .deployment_environments
            .iter()
            .filter(|deployment| {
                let (kind, _) =
                    deplyd_core::command_context::split_deployment_environment(deployment);
                deplyd_core::command_context::resolve_alias(kind) == *name
            })
            .collect();
        if deployments.is_empty() {
            println!("  {shown:<width$}  {} workflow(s)", matched.len());
        } else {
            println!(
                "  {shown:<width$}  {} workflow(s), {} deployment environment(s)",
                matched.len(),
                deployments.len()
            );
        }
        for deployment in deployments {
            println!(
                "{DIM}  {:<width$}    {}{DIM:#}",
                "",
                terminal::clean(deployment)
            );
        }
        for index in matched {
            println!(
                "{DIM}  {:<width$}    {}{DIM:#}",
                "",
                terminal::clean(&context.facts[index].file)
            );
        }
    }

    println!();
    println!("{DIM}Use any of these, or a prefix: deplyd -E <name>{DIM:#}");
    println!();
}
