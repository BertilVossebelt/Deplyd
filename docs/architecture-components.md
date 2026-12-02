# Architecture: components

This page shows the parts of the code. Deplyd is built from three crates:

- The **CLI** (`deplyd`) parses arguments, prints the report or JSON, and starts
  watchers.
- The **verdict engine** (`deplyd-core`) reads the workflows, turns runs into
  targets and decides the verdict. It returns data and never prints.
- The **gateway** (`deplyd-gateway`) is the only part that runs a process, opens a
  connection or moves a file. It only reads from git and GitHub.

Each part may only use the one after it.

```mermaid
flowchart TD
    cli["<b>CLI</b><br/>deplyd"]
    engine["<b>Verdict engine</b><br/>deplyd-core"]
    gateway["<b>Gateway</b><br/>deplyd-gateway"]

    git[(git)]
    github[(GitHub API)]
    server[(verify endpoint)]
    gh[(gh CLI)]
    hooks[(your hooks)]

    cli --> engine --> gateway
    gateway --> git
    gateway --> github
    gateway --> server
    gateway --> gh
    gateway --> hooks
```

The CLI prints what the verdict engine returns, or serialises it as JSON. So a script
and a person get the same answer.

The build makes sure that only the gateway can open a connection, start a process
or move a file:

- `reqwest` is a dependency of the gateway alone. Code elsewhere that opens a
  connection does not compile.
- `clippy.toml` refuses `std::process::Command`, `fs::remove_file` and `fs::rename`
  outside the gateway. A test checks that no other crate turns the lint off.

See [Read-only](read-only.md) for what the gateway allows and refuses.

## A check, start to end

A check is the path one command takes, from its arguments to its answer.
`deplyd status pr 412` takes all eight steps. Other commands take a part of them.

```mermaid
flowchart TD
    subgraph read ["Read"]
        direction LR
        selfcheck["1 Self-check<br/><i>CLI</i>"] --> context["2 Context<br/><i>engine</i>"]
        context --> token["3 Token<br/><i>gateway</i>"] --> runs["4 Runs<br/><i>engine</i>"]
    end
    subgraph decide ["Decide"]
        direction LR
        targets["5 Targets<br/><i>engine</i>"] --> verify["6 Verify<br/><i>engine</i>"]
        verify --> verdict["7 Verdict<br/><i>engine</i>"] --> output["8 Output<br/><i>CLI</i>"]
    end
    read --> decide
```

1. **Self-check.** The CLI first tests the gateway's read-only guards, and refuses
   to start if one is broken.
2. **Context.** The context is everything a command needs to know about the
   repository: its deploy workflows, their environments, and your corrections from
   `.deplyd.json`. [`context`](../crates/deplyd-core/src/context.rs) builds it from
   the workflow files. For a repository without deploy workflows, Deplyd falls back
   to GitHub Deployments.
3. **Token.** The gateway takes `GITHUB_TOKEN`, or else asks `gh auth token`.
4. **Runs.** [`github`](../crates/deplyd-core/src/github.rs) reads the newest runs of
   each deploy workflow for the chosen environment. Every request names a fixed
   route in the gateway; the verdict engine never builds a URL.
5. **Targets.** A target is one deploy job and the commit it deployed.
   [`targets`](../crates/deplyd-core/src/targets.rs) builds them from the runs. When
   the run's ref says nothing, it reads the commit from the job's `actions/checkout`
   log.
6. **Verify.** [`version`](../crates/deplyd-core/src/version.rs) asks each `verify`
   endpoint which commit it runs, without the GitHub token.
7. **Verdict.** [`verdict`](../crates/deplyd-core/src/verdict.rs) checks with git if
   the change is in each target's commit, and
   [`history`](../crates/deplyd-core/src/history.rs) looks for reverts and copies.
8. **Output.** [`render`](../crates/deplyd/src/render.rs) prints the verdict, or
   `--json` serialises it. The exit code comes from the verdict too.

[Verdicts](verdicts.md) explains the rules in steps 5 to 7.

## A watch

`deplyd watch` looks at GitHub again after every interval. Each look reads the runs
and builds the targets, the same way [a check](#a-check-start-to-end) does. The watch
stores what it saw as a snapshot, and compares the snapshot with the one from the
look before. Each difference becomes an event, like a deploy that succeeded.

```mermaid
flowchart LR
    look["look, and store<br/>a snapshot"] --> compare{"compare with the<br/>last snapshot"}
    compare -->|events| report["print, and<br/>run hooks"]
    report --> wait["wait, or exit<br/>when asked to stop"]
    wait --> look
```

- [`watch`](../crates/deplyd-core/src/watch.rs) compares two snapshots and returns
  events: `deploy.started`, `deploy.succeeded`, `deploy.failed` and `change.live`.
  It does not poll, wait or print, so it is tested without a network or a clock.
- The CLI owns the loop, the waiting and the pauses for the rate limit.
- A hook gets each event as JSON on stdin. The gateway runs it directly, never
  through a shell, and stops it with everything it started when it hangs.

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
