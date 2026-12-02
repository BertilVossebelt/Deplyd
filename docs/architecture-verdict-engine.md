# Architecture: verdict engine

The verdict engine is the crate `deplyd-core`. It reads the workflows, turns deploy runs
into targets and decides the verdict. It returns data and never prints, and it reaches
git, GitHub and the network only through the gateway. This page shows its modules and
how they work together. [Components](architecture-components.md) shows where the crate
sits next to the CLI and the gateway.

The diagram shows the module groups and the data each group hands on. The CLI calls
each group and prints what comes back.

```mermaid
flowchart TD
    repository["<b>Reading the repository</b><br/>yaml, detect, settings,<br/>context, repo"]
    github["<b>Reading GitHub</b><br/>github, cache"]
    deciding["<b>Deciding</b><br/>targets, version,<br/>verdict, history"]
    lists["<b>Change lists</b><br/>report, when"]
    cli["<b>CLI</b>"]
    watching["<b>Watching</b><br/>watch, watchers,<br/>startup"]

    repository -->|context| github
    github -->|runs, jobs, logs| deciding
    repository -->|context, git reads| deciding
    deciding -->|targets| lists
    deciding -->|verdict| cli
    lists -->|rows| cli
    cli -->|snapshots| watching
```

## Reading the repository

These modules build the context: everything a command needs to know about the
repository. [`context`](../crates/deplyd-core/src/context.rs) reads each file in
`.github/workflows`, and [`detect`](../crates/deplyd-core/src/detect.rs) finds what each
workflow deploys, with the YAML reader in [`yaml`](../crates/deplyd-core/src/yaml.rs).
The context then adds your corrections from `.deplyd.json` and the defaults from the
config directory. [Detection](auto-configuration.md) explains the rules, and
[Workflow YAML](workflow-yaml.md) explains what the YAML reader accepts.

| Module                                                 | Description                                                                 |
|--------------------------------------------------------|-----------------------------------------------------------------------------|
| [`yaml`](../crates/deplyd-core/src/yaml.rs)             | parses a workflow file, and refuses YAML it does not support with the line number |
| [`detect`](../crates/deplyd-core/src/detect.rs)         | finds the jobs, environments and paths of one workflow                      |
| [`settings`](../crates/deplyd-core/src/settings.rs)     | loads and saves `deplyd.settings.json` and `.deplyd.json`                   |
| [`context`](../crates/deplyd-core/src/context.rs)       | builds the context, and chooses the environment from `--environment`        |
| [`repo`](../crates/deplyd-core/src/repo.rs)             | asks git read-only questions through the gateway, like "is this commit an ancestor?" |

## Reading GitHub

[`github`](../crates/deplyd-core/src/github.rs) reads the deploy runs, their jobs and
logs, GitHub Deployments and pull requests. Every request names a fixed route in the
gateway, so the verdict engine never builds a URL. It keeps answers in memory for one
look, and a watcher clears them before the next look.
[`cache`](../crates/deplyd-core/src/cache.rs) keeps facts that cannot change in a file
in the config directory, like the commit a finished job checked out. The cache never
holds the run list. [API usage](api-usage.md) lists what each command costs.

| Module                                           | Description                                                            |
|--------------------------------------------------|------------------------------------------------------------------------|
| [`github`](../crates/deplyd-core/src/github.rs)   | reads runs, jobs, logs, deployments and pull requests, and notes rate limits and failed reads |
| [`cache`](../crates/deplyd-core/src/cache.rs)     | keeps checkout commits, pull request branches and merge commits between runs |

## Deciding

A target is one deploy job and the commit it deployed.
[`targets`](../crates/deplyd-core/src/targets.rs) builds the targets from the runs that
[`github`](../crates/deplyd-core/src/github.rs) reads. When the run's ref says nothing,
it reads the commit from the job's `actions/checkout` log.
[`version`](../crates/deplyd-core/src/version.rs) then asks each `verify` endpoint which
commit the server runs. [`verdict`](../crates/deplyd-core/src/verdict.rs) checks with git
if a change is in each target's commit, and returns the verdict and the exit code as
data. [Verdicts](verdicts.md) explains the rules.

| Module                                             | Description                                                              |
|----------------------------------------------------|--------------------------------------------------------------------------|
| [`targets`](../crates/deplyd-core/src/targets.rs)   | turns deploy runs into targets, each with its commit, skipped steps and paths |
| [`version`](../crates/deplyd-core/src/version.rs)   | compares the commit a server reports with the commit of its target       |
| [`verdict`](../crates/deplyd-core/src/verdict.rs)   | decides if a pull request or commit is live, per target, as data for the CLI and `--json` |
| [`history`](../crates/deplyd-core/src/history.rs)   | finds reverts of a commit, and copies of it under another sha            |

## Change lists

`deplyd status` shows lists of changes: what is live, and what is pending.
[`report`](../crates/deplyd-core/src/report.rs) builds these lists from the targets and
git history. It names the pull request of each commit where it can, and it leaves out
pull requests from the sync branches in `.deplyd.json`. With `groupMergedCommits`, it
puts the commits of a pull request merged with a merge commit in one row. It decides
nothing about verdicts.
[`when`](../crates/deplyd-core/src/when.rs) gives the CLI the times from GitHub in the
local time zone.

| Module                                         | Description                                                                |
|------------------------------------------------|----------------------------------------------------------------------------|
| [`report`](../crates/deplyd-core/src/report.rs) | builds the rows of live, pending and newly deployed changes, for one author or everyone |
| [`when`](../crates/deplyd-core/src/when.rs)     | turns a GitHub timestamp into the local date and minute                    |

## Watching

A watcher is a `deplyd watch` that keeps running in the background. After each look,
the CLI stores what it saw as a snapshot: the runs, and the changes that are live.
[`watch`](../crates/deplyd-core/src/watch.rs) compares two snapshots and returns the
events, like `deploy.succeeded`. It does not poll, wait or print. Each watcher has a
record in the config directory, and a startup item can start it again at login or at
boot.

| Module                                               | Description                                                         |
|------------------------------------------------------|---------------------------------------------------------------------|
| [`watch`](../crates/deplyd-core/src/watch.rs)         | compares two snapshots and returns the events between them          |
| [`watchers`](../crates/deplyd-core/src/watchers.rs)   | keeps each watcher's record: arguments, state, heartbeat and stop request |
| [`startup`](../crates/deplyd-core/src/startup.rs)     | writes the startup item that runs `deplyd watch start <id>`         |

[< README](../README.md)
