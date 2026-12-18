# Commands

`status` and `watch` report per [target](concepts.md#target). Most of the time you only need `status` and `watch`. The other commands set Deplyd up,
list what it knows, or manage watchers running in the background.

## Shorter commands

`dp` is the same binary under a shorter name, so `dp status` works too. The installers
add `dp`; an install from source with `cargo install` gives only `deplyd`.

You can shorten each word, as long as it stays unambiguous. So with `dp`, commands like
`dp li env` or even `dp s p 412 -E s` work.

Every command offers the options it acts on, plus the options its group of commands
shares, like `--json` on `status` and `watch`. `deplyd <command> --help` lists them for that command.

## Status

`status` answers what is deployed right now, and exits straight away.

```bash
deplyd status                 # what each target is running, what is pending, and your changes in it
deplyd status pr <number>     # is that pull request live?
deplyd status commit <ref>    # is that commit live? any ref, HEAD included
deplyd status run <id>        # the changes a deploy run or deployment shipped, per target
```

[Output](output.md) explains the report line by line, and [Scripting](scripting.md)
the exit codes.

## Watch

`watch` keeps running and prints deploys and changes as they happen. `watch pr` and
`watch commit` stop once that change is live, or once the pull request is closed
without merging. [Watching](watching.md) explains
watchers in the background, at login and at boot.

```bash
deplyd watch                  # deploys and changes going live, as they happen
deplyd watch pr <number>      # watch until that pull request is live
deplyd watch commit <ref>     # watch until that commit is live
deplyd watch stop <id>        # ask a background watcher to stop, at boot too
deplyd watch restart <id>     # restart background watchers
deplyd watch start <id>       # start an at-login or at-boot watch now
deplyd watch log <id>         # show a watcher's log
```

## List

`list` shows what Deplyd found or keeps. Use it to find the values other commands
take, like an environment for `--environment` or a run ID for `status run`.

```bash
deplyd list environments      # environments that -E accepts
deplyd list runs              # recent deploy runs and deployments, with their IDs
deplyd list authors           # names that -A accepts
deplyd list watchers          # background watchers
deplyd list hooks             # registered hooks
```

## Hooks

A [hook](concepts.md#hook) runs on each event of a watch.
[Set up hooks](hooks.md) shows how to set one up, and
[Hook events](hook-events.md) what it receives.

```bash
deplyd hooks add <script>     # register a hook
deplyd hooks remove <script>  # remove a hook
deplyd hooks test             # run every hook once with a made-up event
```

## Config

Deplyd detects how your repo deploys. `config` shows what it detected, and
`config init` writes it to a file you can correct. See
[Configuration](configuration.md).

```bash
deplyd config                 # show the detected configuration
deplyd config init            # write it to a file you can edit
```

## Remember

`remember` saves a default for an option, so you don't have to type it every time.
Deplyd saves the defaults for your user account, so they apply to every repo.

```bash
deplyd remember author <name>     # set default for -A
deplyd remember environment <env> # set default for -E
deplyd remember repo <path>       # set default for -R
deplyd remember depth <n>         # set default for -D
deplyd remember take <n>          # set default for -T
deplyd remember skip <n>          # set default for -S
deplyd remember sort <order>      # set default for --sort
deplyd remember every <duration>  # set default for --every
deplyd remember <default> reset   # clear that default
```

## Other

These commands set up, check, update or remove Deplyd itself.

```bash
deplyd completions bash       # completion script for bash, zsh, fish, powershell or elvish
deplyd quota                  # remaining GitHub API rate limit
deplyd check                  # run the read-only self-check
deplyd update                 # check for a newer release
deplyd uninstall              # how to remove it from this machine
```

## Options

### Filters

Filters narrow the report to one environment, or to the changes of one person.
Without `--author` or `--anyone`, Deplyd lists your own changes. They apply to
`status`, `watch` and `config`. `--environment` also applies to `list runs`.

| Option                    | Description                             | Default                |
|---------------------------|-----------------------------------------|------------------------|
| `-E, --environment <env>` | only this environment; a prefix will do |                        |
| `-A, --author <name>`     | only changes by this author             | `git config user.name` |
| `-N, --anyone`            | changes by every author                 |                        |

### History

These options set how far back Deplyd reads. A target that last deployed a long time ago
may need a larger `--look-back` to be found. `--take` and `--skip` page through the list
of changes, and `--sort` sets its order. `--depth` and `--look-back` apply to `status`
and `watch`, `--take`, `--skip` and `--sort` to `status` only.

| Option                   | Description                                             | Default |
|--------------------------|---------------------------------------------------------|---------|
| `-D, --depth <n>`        | how many commits back to read per target                | 200     |
| `-L, --look-back <runs>` | how many runs to read per deploy workflow, at most 100  | 15      |
| `-T, --take <n>`         | how many changes to list                                | 10      |
| `-S, --skip <n>`         | how many changes to skip, for paging                    | 0       |
| `-O, --sort <order>`     | order of the changes: `commit` or `merged`              | commit  |

With `commit`, each change is listed at the date of its newest commit. A pull request
that was open for a while then appears below changes that were merged before it. With
`merged`, each change is listed at the moment it landed on the deployed branch, and a
pull request merged with a merge commit is one row, at the date of that merge commit.

### General

These options apply to the commands in the last column.

| Option                   | Description                                              | Default | Commands                   |
|--------------------------|----------------------------------------------------------|---------|----------------------------|
| `-J, --json`             | machine-readable output, see [Scripting](scripting.md#json) |      | `status`, `watch`          |
| `-R, --repo-path <path>` | the repo to open                                         | the cwd | anything that opens a repo |
| `-K, --show-skipped`     | list every skipped step, not a count when there are more than 3 |  | `status` |
| `-F, --force`            | rewrite a file that exists                               |         | `config init`              |
| `-H, --help`             | show help; on `status` and `watch` also the report's terms |       | anything                   |

[< README](../README.md)
