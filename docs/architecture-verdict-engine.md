# Verdict engine

The verdict engine is the crate `deplyd-core`. It reads the workflows, turns deploy runs
into targets and decides the verdict. It returns data and never prints, and it reaches
git, GitHub and the network only through the gateway. This page shows its modules and
how they work together. [Components](architecture-components.md) shows where the crate
sits next to the CLI and the gateway.

Each folder in the crate holds one group of modules, and each file is named after what
it does. The diagram shows the groups and the data each group hands on. The CLI calls
each group and prints what comes back.

![The module groups of the verdict engine and the data they hand on](images/diagrams/verdict-engine-light.svg#only-light)
![The module groups of the verdict engine and the data they hand on](images/diagrams/verdict-engine-dark.svg#only-dark)

## Reading the repository

These modules build the context: everything a command needs to know about the
repository. [`command_context`](../crates/deplyd-core/src/command_context.rs) reads each
file in `.github/workflows`, and
[`find_deploy_jobs`](../crates/deplyd-core/src/workflows/find_deploy_jobs.rs) finds what
each workflow deploys, with the YAML reader in
[`parse_workflow_yaml`](../crates/deplyd-core/src/workflows/parse_workflow_yaml.rs).
The context then adds your corrections from `.deplyd.json` and the defaults from the
config directory. [Detection](auto-configuration.md) explains the rules, and
[Workflow YAML](workflow-yaml.md) explains what the YAML reader accepts.

| Module | Description |
|--------|-------------|
| [`workflows/parse_workflow_yaml`](../crates/deplyd-core/src/workflows/parse_workflow_yaml.rs) | parses a workflow file, and refuses YAML it does not support with the line number |
| [`workflows/find_deploy_jobs`](../crates/deplyd-core/src/workflows/find_deploy_jobs.rs) | finds the jobs, environments and paths of one workflow |
| [`settings/settings_files`](../crates/deplyd-core/src/settings/settings_files.rs) | loads and saves `deplyd.settings.json` and `.deplyd.json` |
| [`command_context`](../crates/deplyd-core/src/command_context.rs) | builds the context, and chooses the environment from `--environment` |
| [`git/ask_git`](../crates/deplyd-core/src/git/ask_git.rs) | asks git read-only questions through the gateway, like "is this commit an ancestor?" |
| [`git/find_reverts_and_copies`](../crates/deplyd-core/src/git/find_reverts_and_copies.rs) | finds reverts of a commit, and copies of it under another sha |

## Reading GitHub

The modules in [`github`](../crates/deplyd-core/src/github/) read the deploy runs,
their jobs and logs, GitHub Deployments and pull requests. Every request goes through
[`github_client`](../crates/deplyd-core/src/github/github_client.rs) and names a fixed
route in the gateway, so the verdict engine never builds a URL. The client keeps
answers in memory for one look, and a watcher clears them before the next look.
[`remembered_github_facts`](../crates/deplyd-core/src/github/remembered_github_facts.rs)
keeps facts that cannot change in a file in the config directory, like the commit a
finished job checked out. The cache never holds the run list.
[API usage](api-usage.md) lists what each command costs.

| Module | Description |
|--------|-------------|
| [`github/github_client`](../crates/deplyd-core/src/github/github_client.rs) | sends every request, and notes rate limits and failed reads |
| [`github/github_answers`](../crates/deplyd-core/src/github/github_answers.rs) | the runs, jobs and pull requests as GitHub returns them |
| [`github/read_runs_and_jobs`](../crates/deplyd-core/src/github/read_runs_and_jobs.rs) | reads workflow runs, their jobs and the jobs' logs |
| [`github/read_deployments`](../crates/deplyd-core/src/github/read_deployments.rs) | reads GitHub Deployments: the commit a run deployed, and deploys made outside Actions |
| [`github/read_pull_requests`](../crates/deplyd-core/src/github/read_pull_requests.rs) | reads pull requests, and the pull request that merged a commit |
| [`github/read_rate_limit`](../crates/deplyd-core/src/github/read_rate_limit.rs) | reads the rate limit, and the latest release of Deplyd |
| [`github/remembered_github_facts`](../crates/deplyd-core/src/github/remembered_github_facts.rs) | keeps checkout commits, pull request branches and merge commits between runs |

## Deciding

A target is one deploy job and the commit it deployed. The modules in
[`targets`](../crates/deplyd-core/src/targets/) build the targets from the runs that
the `github` modules read.
[`find_newest_deploy_per_target`](../crates/deplyd-core/src/targets/find_newest_deploy_per_target.rs)
walks the runs of each deploy workflow and finds the newest deploy of each target.
When the run's ref says nothing,
[`read_commit_from_checkout_log`](../crates/deplyd-core/src/targets/read_commit_from_checkout_log.rs)
reads the commit from the job's `actions/checkout` log.
[`ask_server_for_its_commit`](../crates/deplyd-core/src/targets/ask_server_for_its_commit.rs)
then asks each `verify` endpoint which commit the server runs.

The modules in [`verdict`](../crates/deplyd-core/src/verdict/) check with git if a
change is in each target's commit, and return the verdict and the exit code as data.
[`judge_target`](../crates/deplyd-core/src/verdict/judge_target.rs) decides the verdict
of one target. [`judge_change`](../crates/deplyd-core/src/verdict/judge_change.rs)
combines the verdicts of the targets into the verdict on the change.
[Verdicts](verdicts.md) explains the rules.

| Module | Description |
|--------|-------------|
| [`targets/target`](../crates/deplyd-core/src/targets/target.rs) | a target: its commit, skipped steps, paths and doubts |
| [`targets/find_newest_deploy_per_target`](../crates/deplyd-core/src/targets/find_newest_deploy_per_target.rs) | walks the runs per deploy workflow, and finds the newest deploy of each target |
| [`targets/turn_job_into_target`](../crates/deplyd-core/src/targets/turn_job_into_target.rs) | turns one deploy job, or a deployment made outside Actions, into a target |
| [`targets/read_commit_from_checkout_log`](../crates/deplyd-core/src/targets/read_commit_from_checkout_log.rs) | reads the commit a job checked out from its log |
| [`targets/find_newer_unfinished_runs`](../crates/deplyd-core/src/targets/find_newer_unfinished_runs.rs) | finds newer runs that are unfinished, failed or cancelled part-way, which may have changed part of a target |
| [`targets/name_targets`](../crates/deplyd-core/src/targets/name_targets.rs) | gives each target the short name it reports under |
| [`targets/ask_server_for_its_commit`](../crates/deplyd-core/src/targets/ask_server_for_its_commit.rs) | compares the commit a server reports with the commit of its target |
| [`verdict/verdict_data`](../crates/deplyd-core/src/verdict/verdict_data.rs) | the verdicts, the reports and the exit code, as data for the CLI and `--json` |
| [`verdict/judge_change`](../crates/deplyd-core/src/verdict/judge_change.rs) | finds the pull request or commit, and combines the verdicts of its targets |
| [`verdict/judge_target`](../crates/deplyd-core/src/verdict/judge_target.rs) | decides the verdict of one target, and lowers it for each doubt |
| [`verdict/find_change_in_deploy`](../crates/deplyd-core/src/verdict/find_change_in_deploy.rs) | finds a change in a deployed commit: as an ancestor, through its merged branch or as a copy |
| [`verdict/json_documents`](../crates/deplyd-core/src/verdict/json_documents.rs) | the other documents that `--json` prints |

## Change lists

`deplyd status` shows lists of changes: what is live, and what is pending. The modules
in [`change_lists`](../crates/deplyd-core/src/change_lists/) build these lists from
the targets and git history. They name the pull request of each commit where they can,
and leave out pull requests from the sync branches in `.deplyd.json`. With
`groupMergedCommits`, they put the commits of a pull request merged with a merge
commit in one row. They decide nothing about verdicts.

| Module | Description |
|--------|-------------|
| [`change_lists/list_author_changes`](../crates/deplyd-core/src/change_lists/list_author_changes.rs) | builds the rows of live changes per target, for one author or everyone |
| [`change_lists/pending_and_deployed_changes`](../crates/deplyd-core/src/change_lists/pending_and_deployed_changes.rs) | lists the changes pending for a target, and the changes a deploy brought |
| [`change_lists/group_merged_pull_requests`](../crates/deplyd-core/src/change_lists/group_merged_pull_requests.rs) | groups the commits of a merged pull request, and hides sync branches |
| [`change_lists/github_time_to_local_time`](../crates/deplyd-core/src/change_lists/github_time_to_local_time.rs) | turns a GitHub timestamp into the local date and minute |

## Watching

A watcher is a `deplyd watch` that keeps running in the background. After each look,
the CLI stores what it saw as a snapshot: the runs, and the changes that are live.
[`events_between_looks`](../crates/deplyd-core/src/watching/events_between_looks.rs)
compares two snapshots and returns the events, like `deploy.succeeded`. It does not
poll, wait or print. Each watcher has a record in the config directory, and a startup
item can start it again at login or at boot.

| Module | Description |
|--------|-------------|
| [`watching/events_between_looks`](../crates/deplyd-core/src/watching/events_between_looks.rs) | compares two snapshots and returns the events between them |
| [`watching/watcher_records`](../crates/deplyd-core/src/watching/watcher_records.rs) | keeps each watcher's record: arguments, state, heartbeat and stop request |
| [`watching/startup_items`](../crates/deplyd-core/src/watching/startup_items.rs) | writes the startup item that runs `deplyd watch start <id>` |

[< README](../README.md)
