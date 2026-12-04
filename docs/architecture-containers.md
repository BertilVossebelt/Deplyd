# Containers

This page shows what runs and what is stored. Deplyd is one binary. It runs in two
ways, and keeps its files in one directory. The systems it reads from are on the
[context](architecture-context.md) page.

![The command, the watcher and the config directory](images/diagrams/containers-light.svg#only-light)
![The command, the watcher and the config directory](images/diagrams/containers-dark.svg#only-dark)

- A **command** runs once and exits.
- A **watcher** is a command that keeps running in the background: the same binary
  again, with the same arguments, detached from the terminal. Its output goes to a
  log file.
- A **startup item** starts a watcher at login or at boot.
- The **config directory** holds everything Deplyd keeps.

## Watchers

Each watcher has a record in the config directory: a file with its arguments, its
state and a heartbeat.

- Stopping is a request written into the record, not a signal. The watcher reads it
  the next time it polls GitHub, and exits.
- The heartbeat says the watcher is alive, because a pid can be reused.
- `--at-login` and `--at-boot` write the startup item, a file or a scheduled task
  that runs `deplyd watch start <id>`. See [`startup_items`](../crates/deplyd-core/src/watching/startup_items.rs).
  `--at-login` writes one file in the place each platform already reads at login, so
  it needs no installer and no admin rights. `--at-boot` is not offered on macOS,
  because it would need a LaunchDaemon and root.

## The config directory

The config directory holds these files and folders:

| File                        | Holds                                                         |
|-----------------------------|---------------------------------------------------------------|
| `deplyd.settings.json`      | defaults from `deplyd remember`, and your hooks               |
| `cache/<owner>-<repo>.json` | facts that cannot change: resolved checkout commits, merged pull requests |
| `watchers/`                 | the record and the log of each watcher, and a lock file       |
| `startup/`                  | the record of each startup item                               |
| `overrides/<repo>-<hash>.json` | corrections from `deplyd config init`, when the repo has no `.deplyd.json` |

The cache never holds the run list, so new deploys always show up. Deplyd writes the
settings, the cache and the watcher records next to their final name, and then moves
each one over the old file. A crash, or a second watcher reading at the same moment,
sees the old file or the new one, never half of each.

Deplyd deletes only its own leftover temporary files, and old records and logs of
finished watchers. Every watcher leaves a record and a log behind, and nothing
else limits how many there are.

[< README](../README.md)
