# Architecture: gateway

The gateway is the crate `deplyd-gateway`. It is the only part of Deplyd that runs a
process, opens a connection or moves a file. It only reads from git and GitHub. This
page shows its modules, one level below [components](architecture-components.md).

The diagram shows each group of modules and what it reaches outside Deplyd.

```mermaid
flowchart TD
    selfcheck["<b>selfcheck</b>"]
    gitm["<b>git</b>"]
    requests["<b>http, credential,</b><br/><b>version</b>"]
    git[(git)]
    github[(GitHub API)]
    gh[(gh CLI)]
    server[(verify endpoint)]
    hookm["<b>hook</b>"]
    filesm["<b>files, tidy</b>"]
    hooks[(your hooks)]
    processm["<b>process, background,</b><br/><b>boot</b>"]
    config[(config directory)]
    processes[(deplyd, kill, taskkill,<br/>schtasks, loginctl)]

    selfcheck -->|tests| gitm
    selfcheck -->|tests| requests
    gitm --> git
    requests --> github
    requests --> gh
    requests --> server
    git ~~~ hookm
    server ~~~ filesm
    hookm --> hooks
    hookm -->|time limit| processm
    filesm --> config
    processm --> processes
```

## Git

[`git`](../crates/deplyd-gateway/src/git.rs) is the only place that starts git. A
caller names a verb from a fixed list of 11, and the list has no `push` or
`checkout`. Before git starts, the gateway refuses arguments that would write, like
`fetch --prune` or `config` with a value, and options like `-c` that change what git
runs. It also removes variables such as `GIT_DIR` from git's environment, and stops
git after 60s, or 120s for a fetch.

| Module                                      | Description                                                    |
|---------------------------------------------|----------------------------------------------------------------|
| [`git`](../crates/deplyd-gateway/src/git.rs) | runs one git command from the fixed list, after its arguments pass the checks |

## GitHub and verify requests

These modules make every request Deplyd sends. The GitHub client takes a route, one
of 8 fixed requests inside the repository, and has no way to name a method other than
GET. It sends the token, asks again with an ETag so an unchanged answer is not counted
against the rate limit, and retries once after a dropped connection or a 502 to 504.
The verify client is a separate client without the token. It accepts only http and
https addresses.

| Module                                                     | Description                                                          |
|------------------------------------------------------------|----------------------------------------------------------------------|
| [`http`](../crates/deplyd-gateway/src/http.rs)             | reads one route from the GitHub API with a GET, and reports the rate limit |
| [`credential`](../crates/deplyd-gateway/src/credential.rs) | finds the GitHub token in `GITHUB_TOKEN`, or else from `gh auth token` |
| [`version`](../crates/deplyd-gateway/src/version.rs)       | asks a `verify` endpoint with a GET which commit it runs             |

## Processes and watchers

These modules start the processes that are not git, gh or a hook. A watcher is the
same `deplyd` binary started again with the same arguments, detached from the
terminal, with its output appended to a log file. A process that runs past its time
limit is stopped together with the processes it started. `boot` writes outside the
config directory, but only when you ask for `--at-boot`.

| Module                                                     | Description                                                          |
|------------------------------------------------------------|----------------------------------------------------------------------|
| [`process`](../crates/deplyd-gateway/src/process.rs)       | waits for a process up to a time limit, then stops it and what it started |
| [`background`](../crates/deplyd-gateway/src/background.rs) | starts a watcher, detached, with its output in a log file            |
| [`boot`](../crates/deplyd-gateway/src/boot.rs)             | makes a watcher start at boot: a scheduled task on Windows, `loginctl enable-linger` on Linux |

## Hooks

A hook is your own script, and it gets each watch event. The gateway runs it
directly, never through a shell, so nothing in the event can become a command. The
event goes to the hook as JSON on stdin, not in its arguments or its environment. A
hook that takes longer than 30s is stopped with what it started. The gateway returns
the hook's exit code and what it wrote to stderr.

| Module                                         | Description                                                    |
|------------------------------------------------|----------------------------------------------------------------|
| [`hook`](../crates/deplyd-gateway/src/hook.rs) | runs one hook with an event on stdin, and returns how it ended |

## Files

These modules are the only places that move or delete a file. A file is written
next to its final name and then moved over the old file, so a reader sees the old
file or the new one. On Unix only the owner can read what is created. Deplyd deletes
only a record or a log of a watcher, directly inside its own `deplyd/watchers`
folder, and refuses any other path before it touches the file system.

| Module                                           | Description                                                    |
|--------------------------------------------------|----------------------------------------------------------------|
| [`files`](../crates/deplyd-gateway/src/files.rs) | replaces a file in the config directory in one step            |
| [`tidy`](../crates/deplyd-gateway/src/tidy.rs)   | deletes a record or a log of a finished watcher                |

## The self-check

The self-check tests the read-only guards in the built binary. The CLI runs it before
every command, and refuses to start if a guard is broken. It compares the git verbs
with a frozen list, and asks the `git` module to refuse writing arguments without
running git. It also checks that every GitHub route stays inside the repository, and
that the verify client refuses a `file://` address. `deplyd check` prints the
results. See [Read-only](read-only.md) for the list of guards.

| Module                                                     | Description                                                    |
|------------------------------------------------------------|----------------------------------------------------------------|
| [`selfcheck`](../crates/deplyd-gateway/src/selfcheck.rs)   | tests each read-only guard and returns a pass or fail for each |

[< README](../README.md)
