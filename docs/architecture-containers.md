# Architecture: containers

This page shows what runs and what is stored. Deplyd is one binary. It runs in two
ways, and keeps its files in one directory.

```mermaid
flowchart LR
    you([You])
    command["<b>Command</b><br/>deplyd status, …"]
    watcher["<b>Watcher</b><br/>deplyd watch, detached"]
    startup["<b>Startup item</b><br/>file or scheduled task"]
    config[("<b>Config directory</b><br/>settings, cache, records, logs")]

    you -->|runs| command
    command -->|starts| watcher
    command -->|writes| config
    watcher <-->|heartbeat, stop asked?| config
    startup -->|deplyd watch start| watcher
    you -->|watch stop| config
```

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
  that runs `deplyd watch start <id>`. See [`startup`](../crates/deplyd-core/src/startup.rs).
  `--at-login` writes one file in the place each platform already reads at login, so
  it needs no installer and no admin rights. `--at-boot` is not offered on macOS,
  because it would need a LaunchDaemon and root.

## The config directory

The config directory holds these files and folders:

| File                        | Holds                                                         |
|-----------------------------|---------------------------------------------------------------|
| `deplyd.settings.json`      | defaults from `deplyd remember`, and your hooks               |
| `cache/<owner>-<repo>.json` | facts that cannot change: resolved checkout commits, merged pull requests |
| `watchers/`                 | the record and the log of each watcher                        |

The cache never holds the run list, so new deploys always show up. Deplyd writes each
file next to its final name and then moves it over the old file. A crash, or a second
watcher reading at the same moment, sees the old file or the new one, never half of
each.

Deplyd deletes only its own leftover temporary files, and old records and logs of
finished watchers. Every watcher leaves a record and a log behind, and nothing
else limits how many there are.

[< README](../README.md)
