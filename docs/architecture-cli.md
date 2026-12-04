# CLI

The CLI is the front of the `deplyd` binary, the crate `crates/deplyd`. It parses the
arguments, prints the report or JSON, owns the watch loop and starts watchers. It
decides nothing itself: the verdict engine decides, and the CLI shows the answer. This
page zooms in on the CLI from [components](architecture-components.md).

The folders of the CLI follow the command line. `commands` has one folder or file per
command, named as you type it, such as `commands/status/run` for `deplyd status run`.
The diagram shows `main`, the main folders, and what they use outside the CLI.

![The modules of the CLI and what they use](images/diagrams/cli-light.svg#only-light)
![The modules of the CLI and what they use](images/diagrams/cli-dark.svg#only-dark)

A command that is not a watch goes from the verdict engine straight to the output.
A watch passes through the watch loop, which prints each event as it comes.

## Arguments

[`command_line`](../crates/deplyd/src/command_line/) describes every command with
`clap`. Each command carries only the options it uses, so its `--help` lists exactly
those. `main` then asks the command for all options at once, with a default for each
one the command does not offer. The same folder builds the command line that a watcher
or a startup item runs later.

| Module | Description |
|--------|-------------|
| [`command_line/commands_and_options`](../crates/deplyd/src/command_line/commands_and_options.rs) | the commands and options |
| [`command_line/argument_values`](../crates/deplyd/src/command_line/argument_values.rs) | reads a pull request number or a run ID from an argument |
| [`command_line/change_to_check`](../crates/deplyd/src/command_line/change_to_check.rs) | the pull request or commit that `status` or `watch` checks |
| [`command_line/background_arguments`](../crates/deplyd/src/command_line/background_arguments.rs) | the command line of a watcher or a startup item |
| [`command_line/help`](../crates/deplyd/src/command_line/help.rs) | `--help`, `--version` and the reading key under the help of verdict commands |
| [`command_line/typed_wrong`](../crates/deplyd/src/command_line/typed_wrong.rs) | the message for a command line that was typed wrong |

## Running a command

[`main`](../crates/deplyd/src/main.rs) runs every command. First it tests the
read-only guards of the gateway, and exits with code 2 if one is broken. Then it parses
the arguments and runs the command. Commands that need no repository, like `check` and
`update`, finish first. The others read the settings, open the clone, build the context
and choose the environment. Only commands that need GitHub open it, usually after
those steps. For `status` and `watch`, `main` then reads the runs and builds the targets, and
hands them to the command.

The modules in [`report_inputs`](../crates/deplyd/src/report_inputs/) do these steps
for `main`. Each one stops with a message when there is nothing to report on, for
example when the allowance of the GitHub token is spent.

| Module | Description |
|--------|-------------|
| [`report_inputs/open_local_repository`](../crates/deplyd/src/report_inputs/open_local_repository.rs) | opens the clone, and falls back to GitHub Deployments when no workflow deploys |
| [`report_inputs/connect_to_github`](../crates/deplyd/src/report_inputs/connect_to_github.rs) | opens GitHub with your token |
| [`report_inputs/author_to_report_on`](../crates/deplyd/src/report_inputs/author_to_report_on.rs) | chooses whose changes a report is about |
| [`report_inputs/collect_deploy_runs`](../crates/deplyd/src/report_inputs/collect_deploy_runs.rs) | reads the deploy runs of the chosen environment |
| [`report_inputs/open_server_commit_probe`](../crates/deplyd/src/report_inputs/open_server_commit_probe.rs) | opens the client that asks a `verify` endpoint which commit it runs |

Each command has its own folder in [`commands`](../crates/deplyd/src/commands/). A
command that prints a report has a `command` module that collects the data and a
`print` module that shows it. For example,
[`commands/status/verdict`](../crates/deplyd/src/commands/status/verdict/) runs
`status pr` and `status commit`, which share one path. The other commands work the
same way.

The exit code comes from the verdict for `status pr` and `status commit`. A command
that could not run exits with 2, which is never a verdict. See
[Exit codes and JSON](scripting.md#exit-codes) for each code.

## The watch loop and watchers

`deplyd watch` runs the watch loop in
[`commands/watch/default`](../crates/deplyd/src/commands/watch/default/). Each look
reads the runs, builds the targets and stores a snapshot. The verdict engine compares
the snapshot with the one before and returns events. The loop prints each event, then
kicks each hook with it. A hook that fails does not stop the watch. When GitHub refuses
requests for the rate limit, the loop pauses until the limit resets, and waits at
least one minute.

With `--background`, `--at-login` or `--at-boot`, the watch command does not watch
itself. It writes a record for the watcher, then starts a copy of `deplyd` with the
same arguments, minus the flags that detach it. The copy runs detached from the
terminal. It writes a heartbeat to its record after each look, and exits when the
record says to stop. A watch also ends when the change it waits for is live, or when
the time from `--for` is up.

| Module | Description |
|--------|-------------|
| [`commands/watch/default/command`](../crates/deplyd/src/commands/watch/default/command.rs) | the watch loop: look, compare, print, wait |
| [`commands/watch/default/watch_length_and_interval`](../crates/deplyd/src/commands/watch/default/watch_length_and_interval.rs) | how long a watch runs, how often it looks, and what it waits for |
| [`commands/watch/default/stop_when_change_is_live`](../crates/deplyd/src/commands/watch/default/stop_when_change_is_live.rs) | ends `watch pr` and `watch commit` when the change is live |
| [`commands/watch/default/start_watch_in_background`](../crates/deplyd/src/commands/watch/default/start_watch_in_background.rs) | starts a watcher in the background, at login or at boot |
| [`commands/hooks/run_hooks_for_events`](../crates/deplyd/src/commands/hooks/run_hooks_for_events.rs) | runs the hooks for each watch event |

See [Watch deploys](watching.md) for how to use it.

## Output

Each `print` module prints a report, and the modules in
[`terminal`](../crates/deplyd/src/terminal/) give every report the same look. They
decide nothing: they show what the verdict engine returned. With `--json`, the command
writes the same data as JSON instead, and the progress notes stay off the screen.
Notes and errors go to stderr, so they never end up in redirected output.

| Module | Description |
|--------|-------------|
| [`terminal/colours_and_glyphs`](../crates/deplyd/src/terminal/colours_and_glyphs.rs) | the colours, and the marks beside a verdict |
| [`terminal/text_width`](../crates/deplyd/src/terminal/text_width.rs) | fits text to the terminal width |
| [`terminal/links`](../crates/deplyd/src/terminal/links.rs) | clickable links, where the terminal supports them |
| [`terminal/report_rows`](../crates/deplyd/src/terminal/report_rows.rs) | labelled rows, lined up the same way in every report |
| [`terminal/progress_notes`](../crates/deplyd/src/terminal/progress_notes.rs) | notes on what Deplyd is doing, on stderr |
| [`terminal/stop_and_refuse`](../crates/deplyd/src/terminal/stop_and_refuse.rs) | stops with a message and hints |
| [`terminal/json_output`](../crates/deplyd/src/terminal/json_output.rs) | prints a JSON document |

A pipe or `NO_COLOR` gets no colour and plain ASCII marks. See [Output](output.md)
for how to read a report.

## Config init

`deplyd config init` writes what auto-configuration found to a file you can correct.
The file goes to the config directory, so the repository stays unchanged. When the
repository already has a `.deplyd.json`, `init` writes to that file instead. If the
file exists, `init` refuses to overwrite it without `--force`.

| Module | Description |
|--------|-------------|
| [`commands/config/init`](../crates/deplyd/src/commands/config/init.rs) | builds the file from the context, writes it, and says what each field means |

## Completions

`deplyd completions` prints the completion script for a shell. The PowerShell script
is written by hand, because it also completes environments and authors. It gets them
from the hidden `complete` command of the binary.

| Module | Description |
|--------|-------------|
| [`commands/completions/shell_completion_script`](../crates/deplyd/src/commands/completions/shell_completion_script.rs) | the completion script for each shell, for both names `deplyd` and `dp` |
| [`commands/completions/complete_tab_press`](../crates/deplyd/src/commands/completions/complete_tab_press.rs) | answers the hidden `complete` command with environments or authors |

## The stub GitHub

The stub GitHub lets tests run the binary without a network. When `DEPLYD_STUB_DIR`
points to a folder, `main` reads the GitHub answers and the `verify` answers from
files in that folder. A file named `rate-limited` makes every request look refused.
Release builds ignore the variable.

| Module | Description |
|--------|-------------|
| [`report_inputs/test_stubs`](../crates/deplyd/src/report_inputs/test_stubs.rs) | answers the GitHub routes and the `verify` endpoints from files |

See [Tests](tests.md) for how the tests use it.

[< README](../README.md)
