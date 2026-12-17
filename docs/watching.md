# Watch deploys

`deplyd watch` keeps tabs on your deploys for you. It polls GitHub to catch each
update: a deploy that starts, succeeds or fails. Under a deploy that succeeded, it
lists the changes the deploy brought. The watch reports every deploy. As with `status`,
`--author` and `--anyone` narrow down which changes it lists under a deploy, and
`--environment` picks the environment.

A watch can run in four ways:

| Way                         | Use it to                                                   |
|-----------------------------|-------------------------------------------------------------|
| in your terminal            | follow one deploy, or wait for one change to go live        |
| [in the background](#background) | keep watching while you work, with the output in a log, and a [hook](hooks.md) to notify you |
| [at login](#at-login)       | start a background watch again at every login               |
| [at boot](#at-boot)         | announce every deploy from a server, with a hook             |

## In your terminal

A watch in your terminal shows each update as it happens, until you stop it with
Ctrl+C. Use it to follow a deploy while you wait for it. `watch pr` and `watch commit`
stop by themselves once that change is live, so you do not have to stop them. A
`watch pr` on a pull request that was closed without merging stops at its first look,
with exit code `3`, `NOT DEPLYD`. An open pull request is waited for.

```bash
deplyd watch --anyone --environment production   # every deploy in production, with everyone's changes
deplyd watch pr 412 --for 2h                      # exits the moment it is live, with its verdict's code
deplyd watch commit HEAD                          # exits the moment HEAD is live
deplyd watch --every 5m --json                    # one JSON object per line, per event
```

`--for` stops the watch after that long, even when the change is not live yet. A
`watch pr` or `watch commit` then exits with the verdict of a last look. When the
time runs out during a pause for the rate limit, it exits with `8`, `UNCERTAIN`.
`--every` sets how often it polls GitHub.

## Background

`deplyd watch --background` runs the watch in the background and writes its output
to a log. A watch in the background is called a watcher. Each watcher gets an id,
which the other `watch` commands take.

```bash
deplyd watch --background --environment production
deplyd list watchers            # running watchers
deplyd watch log a1b2c3         # show its log
deplyd watch stop a1b2c3        # ask it to stop
```

> [!NOTE]
> **Why does stopping take up to one interval?**
> `watch stop` writes a request, and the watcher reads it on its next poll. A
> signal would act on another process directly. A request does not, and adds at
> most one interval of delay.

## At login

`--at-login` also registers the watcher as a startup item, so it starts again every
time you log in. It implies `--background`.

```bash
deplyd watch --at-login --environment production
deplyd list watchers            # marks it "at login"
deplyd watch stop a1b2c3        # stops it, and turns off the startup item
deplyd watch start d4e5f6       # start it now, without waiting for the next login
```

## At boot

`--at-boot` starts the watch when the machine starts, whether anyone logs in or
not. Together with a hook, a server can announce every deploy. It runs as the user
account that set it up, and uses the hooks of that account.

```bash
deplyd hooks add ./hooks/slack.sh
deplyd watch --at-boot --anyone --environment staging --every 5m
deplyd watch --at-boot --anyone --environment production --every 5m
```

A watcher looks at one environment, so each environment needs its own watcher. On Windows,
`--at-boot` needs an elevated shell. macOS is not supported.

On Windows the scheduled task cannot read what `gh` keeps in the Credential Manager.
Set `GITHUB_TOKEN` as a user environment variable instead. Set the hook's own
variables as user environment variables too.

When the GitHub API rate limit runs out, a watch waits for it to reset.
`deplyd quota` shows what is left.

## Options

These options apply to every watch.

| Option                | Description                                  |
|-----------------------|----------------------------------------------|
| `--every <duration>`  | poll interval, default 60s, minimum 10s      |
| `--for <duration>`    | stop after this long                         |
| `-B, --background`    | run in the background                        |
| `--at-login`          | also start at every login                    |
| `--at-boot`           | also start at every boot, for servers        |

[< README](../README.md)
