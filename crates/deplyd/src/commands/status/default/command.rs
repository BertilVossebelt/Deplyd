//! `deplyd status`: what is live and pending, per target.

use super::print;
use crate::command_line;
use crate::commands::status;
use crate::commands::status::run;
use crate::terminal;
use crate::terminal::Output;
use crate::terminal::WebBase;
use deplyd_core::change_lists::ChangeOrder;
use deplyd_core::command_context::Context;
use deplyd_core::git::Repo;
use deplyd_core::github::GitHub;
use deplyd_core::targets::TargetSet;
use deplyd_core::verdict;
use std::process::ExitCode;

/// `status`: the target blocks with the live and pending changes, printed or as JSON.
#[allow(clippy::too_many_arguments)]
pub(crate) fn report_status(
    context: &Context,
    repo: &Repo,
    github: &GitHub,
    cache: &mut deplyd_core::github::Cache,
    web: &WebBase,
    output: &Output,
    options: &command_line::Options,
    targets: &TargetSet,
    (depth, take, skip): (usize, u32, u32),
    order: ChangeOrder,
) -> ExitCode {
    // The pending list compares against the default branch, so it needs a
    // fetch. Only say so when one actually happened.
    if matches!(repo.fetch_once(), Ok(true)) {
        output.note("  fetching: so the pending list is current...");
    }

    // JSON lists every change, not a page, so it groups them all.
    let take = if options.json {
        usize::MAX
    } else {
        take as usize
    };
    let mut report = match deplyd_core::change_lists::status(
        repo,
        &targets.targets,
        context.author.as_deref(),
        take,
        skip as usize,
        depth,
        order,
    ) {
        Ok(report) => report,
        Err(error) => terminal::stop(&error.to_string(), &[]),
    };
    let sync_branches = context.sync_branches();
    let group = context.group_merged_commits();
    if order == ChangeOrder::Merged {
        report.name_merge_rows(repo, &targets.targets, sync_branches, github, cache);
    } else if group {
        report.group_merged_pull_requests(repo, &targets.targets, sync_branches, github, cache);
    }
    report.hide_sync_pull_requests(sync_branches, github, cache);

    if options.json {
        let document = verdict::StatusJson {
            author: report.author.clone(),
            environment: context.environment.clone(),
            targets: verdict::target_reports(context, targets),
            changes: report
                .live
                .iter()
                .map(|entry| verdict::ChangeReport {
                    label: entry.label.clone(),
                    author: entry.author.clone(),
                    id: entry.id.clone(),
                    title: entry.title.clone(),
                    commit: entry.sha.clone(),
                    url: run::change_url(web, entry),
                    reverted: deplyd_core::git::was_reverted(&entry.sha, &report.reverted),
                })
                .collect(),
        };
        terminal::print_json(&document);
    } else {
        let lists = targets
            .targets
            .iter()
            .map(|target| {
                let mut pending =
                    deplyd_core::change_lists::pending(repo, target, context.author.as_deref())?;
                if group {
                    pending = deplyd_core::change_lists::group_pending(
                        pending,
                        repo,
                        target,
                        sync_branches,
                        github,
                        cache,
                    );
                }
                Some(deplyd_core::change_lists::hide_sync_pull_requests(
                    pending,
                    sync_branches,
                    github,
                    cache,
                ))
            })
            .collect();
        let pending = status::Pending {
            lists,
            page: status::Page {
                take,
                skip: skip as usize,
            },
        };
        status::target_summary(
            context,
            targets,
            repo,
            web,
            Some(&pending),
            options.show_skipped,
        );
        print::status(context, targets, &report, web, depth);
    }

    ExitCode::SUCCESS
}
