# Components

This page shows the parts of the code. Deplyd is built from three crates:

- The **CLI** (`deplyd`) parses arguments, prints the report or JSON, and starts
  watchers.
- The **verdict engine** (`deplyd-core`) reads the workflows, turns runs into
  targets and decides the verdict. It returns data and never prints.
- The **gateway** (`deplyd-gateway`) is the only part that runs a process, opens a
  connection or moves a file. It only reads from git and GitHub.

The CLI uses the verdict engine and the gateway. The verdict engine uses only the
gateway.

![The CLI, the verdict engine and the gateway, with the systems around them](images/diagrams/components-light.svg#only-light)
![The CLI, the verdict engine and the gateway, with the systems around them](images/diagrams/components-dark.svg#only-dark)

The CLI prints what the verdict engine returns, or serialises it as JSON. So a script
and a person get the same answer.

The build makes sure that only the gateway can open a connection, start a process
or move a file:

- `reqwest` is a dependency of the gateway alone, so code elsewhere cannot use it to
  open a connection.
- `clippy.toml` refuses `std::process::Command`, `fs::remove_file` and `fs::rename`
  outside the gateway. A test checks that no other crate turns the lint off.

See [Read-only](read-only.md) for what the gateway allows and refuses.

## A check, start to end

A check is the path one command takes, from its arguments to its answer.
`deplyd status pr 412` takes all eight steps. Other commands take a part of them.

![The eight steps of a check, across the components](images/diagrams/check-light.svg#only-light)
![The eight steps of a check, across the components](images/diagrams/check-dark.svg#only-dark)

1. **Self-check.** The CLI first tests the gateway's read-only guards, and refuses
   to start if one is broken.
2. **Context.** The context is everything a command needs to know about the
   repository: its deploy workflows, their environments, and your corrections from
   `.deplyd.json`. [`command_context`](../crates/deplyd-core/src/command_context.rs) builds it from
   the workflow files. For a repository without deploy workflows, Deplyd falls back
   to GitHub Deployments.
3. **Token.** The gateway takes `GITHUB_TOKEN`, or else asks `gh auth token`.
4. **Runs.** The [`github`](../crates/deplyd-core/src/github/) modules read the newest runs of
   each deploy workflow for the chosen environment. Every request names a fixed
   route in the gateway; the verdict engine never builds a URL.
5. **Targets.** A target is one deploy job and the commit it deployed.
   The [`targets`](../crates/deplyd-core/src/targets/) modules build them from the runs.
   When the run's ref says nothing, they read the commit from the job's `actions/checkout`
   log.
6. **Verify.** [`ask_server_for_its_commit`](../crates/deplyd-core/src/targets/ask_server_for_its_commit.rs) asks each `verify`
   endpoint which commit it runs, without the GitHub token.
7. **Verdict.** The [`verdict`](../crates/deplyd-core/src/verdict/) modules check with git if
   the change is in each target's commit, and
   [`find_reverts_and_copies`](../crates/deplyd-core/src/git/find_reverts_and_copies.rs) looks for reverts and copies.
8. **Output.** The command's `print` module, such as
   [`status/verdict/print`](../crates/deplyd/src/commands/status/verdict/print.rs), prints the
   verdict, or `--json` serialises it. The exit code comes from the verdict too.

[Verdicts](verdicts.md) explains the rules in steps 5 to 7.

## A watch

`deplyd watch` looks at GitHub again after every interval. Each look reads the runs
and builds the targets, the same way [a check](#a-check-start-to-end) does. The watch
stores what it saw as a snapshot, and compares the snapshot with the one from the
look before. Each difference becomes an event, like a deploy that succeeded.

![The watch loop](images/diagrams/watch-light.svg#only-light)
![The watch loop](images/diagrams/watch-dark.svg#only-dark)

- [`events_between_looks`](../crates/deplyd-core/src/watching/events_between_looks.rs) compares two snapshots and returns
  events: `deploy.started`, `deploy.succeeded`, `deploy.failed` and `change.live`.
  It does not poll, wait or print, so it is tested without a network or a clock.
- The CLI owns the loop, the waiting and the pauses for the rate limit.
- A hook gets each event as JSON on stdin. The gateway starts it without a shell command
  line, and stops it with everything it started when it hangs.

## Details

Each component has its own page that shows its modules and how they work together:

| Page                                            | Shows                                               |
|-------------------------------------------------|-----------------------------------------------------|
| [Verdict engine](architecture-verdict-engine.md) | reading the repo and GitHub, deciding, and watching |
| [Gateway](architecture-gateway.md)              | git, GitHub requests, processes, hooks and files    |
| [CLI](architecture-cli.md)                      | arguments, the watch loop, and the output           |
| [Tests](tests.md)                               | what the tests prove, and how they run without a network |

The rules the components follow have their own pages:
[Auto-configuration](auto-configuration.md), [Workflow YAML](workflow-yaml.md),
[Verdicts](verdicts.md) and [Read-only](read-only.md).

[< README](../README.md)
