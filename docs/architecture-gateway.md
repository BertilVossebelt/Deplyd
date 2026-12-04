# Gateway

The gateway is the crate `deplyd-gateway`. It is the only part of Deplyd that runs a
process, opens a connection or moves a file. It only reads from git and GitHub. This
page shows its modules, one level below [components](architecture-components.md).

The diagram shows each group of modules and what it reaches outside Deplyd.

![The module groups of the gateway and what they reach](images/diagrams/gateway-light.svg#only-light)
![The module groups of the gateway and what they reach](images/diagrams/gateway-dark.svg#only-dark)

## Git

[`read_only_git`](../crates/deplyd-gateway/src/read_only_git.rs) is the only place that starts git. A
caller names a verb from a fixed list of 11, and the list has no `push` or
`checkout`. Before git starts, the gateway refuses arguments that would write, like
`fetch --prune` or `config` with a value, and options like `-c` that change what git
runs. It also removes variables such as `GIT_DIR` from git's environment, and stops
git after 60s, or 120s for a fetch.

| Module | Description |
|--------|-------------|
| [`read_only_git`](../crates/deplyd-gateway/src/read_only_git.rs) | runs one git command from the fixed list, after its arguments pass the checks |

## GitHub and verify requests

These modules make every request Deplyd sends. The GitHub client takes a route, one
of 8 fixed requests inside the repository, and has no way to name a method other than
GET. It sends the token, asks again with an ETag so an unchanged answer is not counted
against the rate limit, and retries once after a dropped connection or a 502 to 504.
The verify client is a separate client without the token. It accepts only http and
https addresses.

| Module | Description |
|--------|-------------|
| [`github_api_requests`](../crates/deplyd-gateway/src/github_api_requests.rs) | reads one route from the GitHub API with a GET, and reports the rate limit |
| [`find_github_token`](../crates/deplyd-gateway/src/find_github_token.rs) | finds the GitHub token in `GITHUB_TOKEN`, or else from `gh auth token` |
| [`request_version_endpoint`](../crates/deplyd-gateway/src/request_version_endpoint.rs) | asks a `verify` endpoint with a GET which commit it runs |

## Processes and watchers

These modules start the processes that are not git, gh or a hook. A watcher is the
same `deplyd` binary started again with the same arguments, detached from the
terminal, with its output appended to a log file. A hook that runs past its time
limit is stopped together with the processes it started. On Unix, git is stopped
alone, so it stays in Deplyd's process group and Ctrl+C still reaches it. On Windows,
every process is stopped together with what it started. `start_at_boot` writes outside the
config directory, but only when you ask for `--at-boot`.

| Module | Description |
|--------|-------------|
| [`wait_for_process`](../crates/deplyd-gateway/src/wait_for_process.rs) | waits for a process up to a time limit, then stops it and what it started |
| [`start_detached`](../crates/deplyd-gateway/src/start_detached.rs) | starts a watcher, detached, with its output in a log file |
| [`start_at_boot`](../crates/deplyd-gateway/src/start_at_boot.rs) | makes a watcher start at boot: a scheduled task on Windows, `loginctl enable-linger` on Linux |

## Hooks

A hook is your own script, and it gets each watch event. The gateway starts it
without a shell command line, so nothing in the event can become a command. The
event goes to the hook as JSON on stdin, not in its arguments or its environment. A
hook that takes longer than 30s is stopped with what it started. The gateway returns
the hook's exit code and what it wrote to stderr.

| Module | Description |
|--------|-------------|
| [`run_hook_program`](../crates/deplyd-gateway/src/run_hook_program.rs) | runs one hook with an event on stdin, and returns how it ended |

## Files

These modules are the only places that move or delete a file. The settings, the
cache and the watcher records are written next to their final name and then moved
over the old file, so a reader sees the old file or the new one. The file from
`deplyd config init` and the startup file your system runs are written in place. On
Unix only the owner can read the files written in one step, and the folders the gateway
makes.

Deplyd deletes only its own temporary file after a failed write, and a record or a log
of a finished watcher. That record or log must sit directly inside its own
`deplyd/watchers` folder: any other path is refused before Deplyd touches the file
system.

| Module | Description |
|--------|-------------|
| [`write_own_files`](../crates/deplyd-gateway/src/write_own_files.rs) | replaces a file in the config directory in one step |
| [`remove_finished_watcher`](../crates/deplyd-gateway/src/remove_finished_watcher.rs) | deletes a record or a log of a finished watcher |

## The self-check

The self-check tests the read-only guards in the built binary. The CLI runs it before
every command, and refuses to start if a guard is broken. It compares the git verbs
with a frozen list, and asks `read_only_git` to refuse writing arguments without
running git. It also checks that every GitHub route stays inside the repository, and
that the verify client refuses a `file://` address. `deplyd check` prints the
results. See [Read-only](read-only.md) for the list of guards.

| Module | Description |
|--------|-------------|
| [`check_the_guard`](../crates/deplyd-gateway/src/check_the_guard.rs) | tests each read-only guard and returns a pass or fail for each |

[< README](../README.md)
