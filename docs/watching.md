# Watching

`deplyd watch` polls GitHub and prints what changed: a deploy starting,
succeeding or failing, and a change crossing from pending to live. `-E`, `-A` and
`--anyone` narrow it as they do `status`.

```bash
deplyd watch --anyone -E production
deplyd watch pr 412 --for 2h          # exits 0 or 1 the moment it is live
deplyd watch commit HEAD              # exits the moment HEAD is live
deplyd watch --every 5m --json        # one JSON object per line, per event
```

| Option                | Description                                  |
|-----------------------|----------------------------------------------|
| `--every <duration>`  | poll interval, default 60s, minimum 10s      |
| `--for <duration>`    | stop after this long                         |
| `-B, --background`    | run in the background                        |
| `--at-login`          | also start at every login                    |
| `--at-boot`           | also start at every boot, for servers        |

## Background

`deplyd watch --background` runs the watch in the background and writes its output
to a log.

```bash
deplyd watch --background -E production
deplyd list watchers            # running watchers
deplyd watch log a1b2c3         # show its log
deplyd watch stop a1b2c3        # ask it to stop
```

## At login

`--at-login` also registers the watch as a startup item.
It implies `--background`.

```bash
deplyd watch --at-login -E production
deplyd list watchers            # marks it "at login"
deplyd watch stop a1b2c3        # stops it and removes the startup item
deplyd watch start d4e5f6       # start it now, without waiting for the next login
```

## At boot

`--at-boot` starts the watch when the machine starts, whether anyone logs in or
not. Together with a hook, a server can announce every deploy. It runs under, and
uses the hooks of, the user account that set it up.

```bash
deplyd hooks add ./example-hooks/slack.sh
deplyd watch --at-boot --anyone -E staging --every 5m
deplyd watch --at-boot --anyone -E production --every 5m
```

A watcher looks at one environment, so each one gets its own. On Windows,
`--at-boot` needs an elevated shell. macOS is not supported.

On Windows the task cannot read what `gh` keeps in the Credential Manager. Set
`GITHUB_TOKEN` as a user environment variable instead, and the hook's own variables
the same way.

When the GitHub API rate limit runs out, a watcher waits for it to reset.
`deplyd quota` shows what is left.

[< README](../README.md)
