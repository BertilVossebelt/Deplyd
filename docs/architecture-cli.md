# Architecture: CLI

The CLI is the front of the `deplyd` binary, the crate `crates/deplyd`. It parses the
arguments, prints the report or JSON, owns the watch loop and starts watchers. It
decides nothing itself: the verdict engine decides, and the CLI shows the answer. This
page zooms in on the CLI from [components](architecture-components.md).

The diagram shows how one command moves through the modules of the CLI.

```mermaid
flowchart TD
    subgraph parse ["Arguments"]
        direction LR
        args([arguments]) --> cli["cli"] --> main["main"]
    end
    subgraph work ["Work"]
        direction LR
        engine["verdict engine"] --> loop["watch loop<br/><i>main</i>"]
    end
    subgraph answer ["Answer"]
        direction LR
        render["render, term<br/>or JSON"] --> code([exit code])
    end
    parse --> work --> answer
```

A command that is not a watch goes from the verdict engine straight to the output.
A watch passes through the watch loop, which prints each event as it comes.

## Arguments

[`cli`](../crates/deplyd/src/cli.rs) describes every command with `clap`. Each command
carries only the options it uses, so its `--help` lists exactly those. `main` then
asks the command for all options at once, with a default for each one the command does
not offer. The same module builds the command line that a watcher or a startup item
runs later.

| Module | Description |
|--------|-------------|
| [`cli`](../crates/deplyd/src/cli.rs) | the commands and options, and the command line of a watcher or a startup item |
| [`completions`](../crates/deplyd/src/completions.rs) | the completion script for each shell, for both names `deplyd` and `dp` |

The PowerShell script is written by hand, because it also completes environments and
authors. It gets them from a hidden `complete` command of the binary.

## Running a command

`main` runs every command. First it tests the read-only guards of the gateway, and
exits with code 2 if one is broken. Then it parses the arguments and runs the command.
Commands that need no repository, like `check` and `update`, finish first. The others
read the settings, open the clone, build the context and choose the environment.
Only commands that need GitHub open it, and only after those steps.

| Module | Description |
|--------|-------------|
| [`main`](../crates/deplyd/src/main.rs) | runs each command, reads the runs, builds the targets, and gives the exit code |

The exit code comes from the verdict for `status pr` and `status commit`. A command
that could not run exits with 2, which is never a verdict. See
[Exit codes and JSON](scripting.md#exit-codes) for each code.

## The watch loop and watchers

`deplyd watch` runs the watch loop in `main`. Each look reads the runs, builds the
targets and stores a snapshot. The verdict engine compares the snapshot with the one
before and returns events. The loop prints each event, then kicks each hook with it.
A hook that fails does not stop the watch. When GitHub refuses requests for the rate
limit, the loop pauses until the limit resets, and waits at least one minute.

With `--background`, `--at-login` or `--at-boot`, `main` does not watch itself. It
writes a record for the watcher, then starts a copy of `deplyd` with the same
arguments, minus the flags that detach it. The copy runs detached from the terminal.
It writes a heartbeat to its record after each look, and exits when the record says
to stop. A watch also ends when the
change it waits for is live, or when the time from `--for` is up.

See [Watch deploys](watching.md) for how to use it.

## Output

[`render`](../crates/deplyd/src/render.rs) prints the reports, the watch events and
the error messages. It decides nothing: it shows what the verdict engine returned.
With `--json`, `main` writes the same data as JSON instead, and `render` keeps
progress notes off the screen. Notes and errors go to stderr, so they never end up in
redirected output.

| Module | Description |
|--------|-------------|
| [`render`](../crates/deplyd/src/render.rs) | prints each report, watch event and error message |
| [`term`](../crates/deplyd/src/term.rs) | the colours, the marks beside a verdict, the terminal width and links |

A pipe or `NO_COLOR` gets no colour and plain ASCII marks. See [Output](output.md)
for how to read a report.

## Config init

`deplyd config init` writes what auto-configuration found to a file you can correct.
The file goes to the config directory, so the repository stays unchanged. When the
repository already has a `.deplyd.json`, `init` writes to that file instead. If the
file exists, `init` refuses to overwrite it without `--force`.

| Module | Description |
|--------|-------------|
| [`init`](../crates/deplyd/src/init.rs) | builds the file from the context, writes it, and says what each field means |

## The stub GitHub

The stub GitHub lets tests run the binary without a network. When `DEPLYD_STUB_DIR`
points to a folder, `main` reads the GitHub answers and the `verify` answers from
files in that folder. A file named `rate-limited` makes every request look refused.
Release builds ignore the variable.

| Module | Description |
|--------|-------------|
| [`stub`](../crates/deplyd/src/stub.rs) | answers the GitHub routes and the `verify` endpoints from files |

See [Tests](tests.md) for how the tests use it.

[< README](../README.md)
