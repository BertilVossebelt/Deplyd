# Commands

Deplyd reports per target: one thing a deploy ships, usually one job in a deploy
workflow, like `deploy-api`. An environment can have several targets.

```
deplyd status                     - what each target is running, what is pending, and your changes in it
       status pr <number>         - is that pull request live?
       status commit <ref>        - is that commit live? any ref, HEAD included
       status run <id>            - the changes a deploy run or deployment shipped, per target

       watch                      - deploys and changes going live, as they happen
       watch pr <number>          - watch until that pull request is live
       watch commit <ref>         - watch until that commit is live
       watch stop <id>            - ask a background watcher to stop, at boot too
       watch restart <id>         - restart background watchers
       watch start <id>           - start an at-login or at-boot watch now
       watch log <id>             - show a watcher's log

       list environments          - environments that -E accepts
       list runs                  - recent deploy runs and deployments, with their IDs
       list authors               - names that -A accepts
       list watchers              - background watchers
       list hooks                 - registered hooks

       hooks add <script>         - register a hook
       hooks remove <script>      - remove a hook
       hooks test                 - kick them all with a made-up event

       config                     - show the detected configuration
       config init                - write it to a file you can edit

       remember author <name>     - set default for -A
       remember environment <env> - set default for -E
       remember repo <path>       - set default for -R
       remember depth <n>         - set default for -D
       remember take <n>          - set default for -T
       remember skip <n>          - set default for -S
       remember every <duration>  - set default for --every
       remember <default> reset   - clear that default

       completions                - shell completion scripts
       quota                      - remaining GitHub API rate limit
       check                      - run the read-only self-check
       update                     - check for a newer release
       uninstall                  - how to remove it from this machine
```
`dp` is the same binary under a shorter name, so `dp status` works too.

Each word shortens as long as it stays unambiguous, so with `dp` commands like
`dp li env` or even `dp s p 412 -E s` work.

Every command offers only the options it acts on, so `deplyd <command> --help` is the
short list that applies to it.

| Option                    | Description                                                     | Default                | Commands                           |
|---------------------------|-----------------------------------------------------------------|------------------------|------------------------------------|
| `-E, --environment <env>` | only this environment; a prefix will do                         |                        | `status`, `watch`, `config`, `list runs` |
| `-A, --author <name>`     | only changes by this author                                     | `git config user.name` | `status`, `watch`, `config`        |
| `-N, --anyone`            | changes by every author                                         |                        | `status`, `watch`, `config`        |
| `-D, --depth <n>`         | how many commits back to read per target                        | 200                    | `status`, `watch`                  |
| `-L, --look-back <runs>`  | how many runs to read per deploy workflow, at most 100          | 15                     | `status`, `watch`                  |
| `-T, --take <n>`          | how many changes to list                                        | 10                     | `status`                           |
| `-S, --skip <n>`          | how many changes to skip, for paging                            | 0                      | `status`                           |
| `-J, --json`              | machine-readable output                                         |                        | `status`, `watch`                  |
| `-R, --repo-path <path>`  | the repo to open                                                | the cwd                | anything that opens a repo         |
| `-F, --force`             | rewrite a file that exists                                      |                        | `config init`                      |
| `-h, --help`              | show help; on `status` and `watch` also the report's terms    |                        | anything                           |

[< README](../README.md)
