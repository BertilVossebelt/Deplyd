# Tests

The test suite checks that Deplyd reads workflows correctly, gives the right
verdicts and never writes to a repository. It runs without a network or a GitHub
account. Git must be installed, because the tests build real repositories.

```bash
cargo test --workspace --all-targets
```

CI runs this on Linux, Windows and macOS. CI also runs `cargo fmt --check` and
`cargo clippy -- -D warnings`.

## What the tests prove

Each section below names one behaviour and the test files that check it.

### Workflows are read correctly

The tests check which workflows deploy, to which environment, and which jobs are
targets. They include workflow shapes from public repositories that Deplyd once
misread, and YAML that the reader was not written for. For that YAML, Deplyd must
read it correctly or refuse it by name.

Files: [`yaml_parser.rs`](../crates/deplyd-core/tests/yaml_parser.rs),
[`adversarial.rs`](../crates/deplyd-core/tests/adversarial.rs),
[`detection.rs`](../crates/deplyd-core/tests/detection.rs),
[`detection_extras.rs`](../crates/deplyd-core/tests/detection_extras.rs),
[`real_world_detection.rs`](../crates/deplyd-core/tests/real_world_detection.rs),
[`targets.rs`](../crates/deplyd-core/tests/targets.rs).

### Verdicts follow reverts, copies and rollbacks

The tests check that a change inside the deployed commit is live and a change after
it is not. A reverted change is reported as reverted, and a revert of that revert
leaves the change live. A cherry-picked copy is found by its trailer or by its
patch. A rollback by re-running an older deploy is reported as what is live. The
commits of a merged pull request are grouped under that pull request.

Files: [`deploys.rs`](../crates/deplyd-core/tests/deploys.rs),
[`merged_pull_requests.rs`](../crates/deplyd-core/tests/merged_pull_requests.rs),
[`report.rs`](../crates/deplyd/tests/report.rs).

### A failed read is not reported as a no

When git or GitHub does not answer, Deplyd reports a missed read or an uncertain
verdict. It does not report "not deployed" or an empty history. When the job log
and the deployment record name different commits, the target becomes uncertain.

Files: [`deploys.rs`](../crates/deplyd-core/tests/deploys.rs),
[`report.rs`](../crates/deplyd/tests/report.rs).

### The text report, the JSON and the exit code agree

The tests run the binary and check the wording, the exit code for each verdict,
and that the JSON gives the same verdict as the text. With `--json`, the JSON is
the only output on stdout. Names and titles from a repository cannot send terminal
escape sequences.

Files: [`report.rs`](../crates/deplyd/tests/report.rs),
[`cli.rs`](../crates/deplyd/tests/cli.rs).

### A watch reports the right events and stops correctly

The tests check that a watch stops at once when the change is already live, and
gives up when its time runs out. Bad durations and too-short intervals are refused
before anything is fetched. Other tests check the watcher records: when a watcher
counts as running, lost or stopped. They also check the files that start a watcher
at login on each platform.

Files: [`watch.rs`](../crates/deplyd/tests/watch.rs),
[`watchers.rs`](../crates/deplyd-core/tests/watchers.rs),
[`startup.rs`](../crates/deplyd-core/tests/startup.rs).

### The read-only guards refuse writes

The tests check that the git gateway refuses a writing argument on an allowed verb,
such as `fetch --prune`. They check that no code outside the gateway starts a
process or removes a file, and that `deplyd check` detects a broken guard. The one
place where Deplyd deletes a file refuses paths outside its own directory. Each
test asserts a refusal. No test runs the dangerous call to find out if it works.

Files: [`guard_git.rs`](../crates/deplyd-gateway/tests/guard_git.rs),
[`guard_source.rs`](../crates/deplyd-gateway/tests/guard_source.rs),
[`guard_selfcheck.rs`](../crates/deplyd-gateway/tests/guard_selfcheck.rs),
[`tidy.rs`](../crates/deplyd-gateway/tests/tidy.rs).

### A bad hook cannot stop a watcher

The tests run hook scripts that never finish, never read their input or print a
large amount of output. The watcher stops such a hook and keeps running. A hook
file that does not exist is reported by name.

Files: [`hook_runner.rs`](../crates/deplyd-gateway/tests/hook_runner.rs).

### The docs match the binary

The tests compare the command list, the exit codes and the `deplyd check` output in
the README and the docs with what the binary does. Other tests build the repository
that a tutorial is written against, run the commands on the page, and compare the
output with the page.

Files: [`readme.rs`](../crates/deplyd/tests/readme.rs),
[`tutorials.rs`](../crates/deplyd/tests/tutorials.rs).

### Repository addresses give the right links

The tests check that a remote URL gives the owner and repository name, and that the
web link keeps an enterprise host and leaves out an SSH port.

Files: [`gh_lookup.rs`](../crates/deplyd-gateway/tests/gh_lookup.rs).

## Tools

The suite uses three tools to run without a network:

- A **sandbox** is a real git repository in a temp directory that cannot reach a
  remote. Git itself refuses every protocol but `file`
  (`GIT_ALLOW_PROTOCOL=file`). `HOME` and the git config point into the sandbox, so
  your own config and stored credentials are out of reach.
- The **stub GitHub** answers the gateway's routes with fixed JSON instead of
  real requests to GitHub. The code above the gateway runs for real.
- A **fixture** is a cut-down repository in
  [`tests/fixtures`](../tests/fixtures/): a set of workflow files, and sometimes a
  `.deplyd.json`. Each one is a workflow shape that Deplyd must read correctly.

The diagram shows how the three tools work together in a test.

```mermaid
flowchart TD
    fixture[fixture] -->|copied into| sandbox[sandbox]
    sandbox --> code[code under test]
    stub[stub GitHub] --> code
    code -.->|refused| remote[(any remote)]
```

The stub GitHub has two forms:

- For tests of the verdict engine, it is a `Transport` built in code
  (`StubGitHub` in [`deplyd-core/tests/support`](../crates/deplyd-core/tests/support/mod.rs)).
- For tests of the binary, it is a folder of files that `DEPLYD_STUB_DIR` points to
  ([`stub.rs`](../crates/deplyd/src/stub.rs)). Release builds ignore this variable.

## Kinds of tests

The suite has four kinds of tests. The diagram shows how they relate: each arrow
goes from a smaller scope to a larger one.

```mermaid
flowchart TD
    unit["<b>Unit tests</b><br/>one module"]
    engine["<b>Engine tests</b><br/>verdict engine,<br/>sandbox, stub GitHub"]
    binary["<b>Binary tests</b><br/>the CLI, run as a process"]
    guard["<b>Guard tests</b><br/>the read-only promise"]

    unit --> engine --> binary
    guard -.- unit
    guard -.- binary
```

### Unit tests

Unit tests sit in a `mod tests` at the bottom of a source file. They test one
module alone, such as turning a GitHub timestamp into local time, or reading the
commit from a `verify` response.

### Engine tests

Engine tests are in [`crates/deplyd-core/tests`](../crates/deplyd-core/tests/). They
run the verdict engine against a sandbox and the stub GitHub. The table lists each
file and what it covers.

| File                       | Covers                                                    |
|----------------------------|-----------------------------------------------------------|
| `yaml_parser.rs`           | the YAML reader, on the shapes workflows are written in   |
| `adversarial.rs`           | YAML the reader was not written for                       |
| `detection.rs`, `detection_extras.rs` | which workflows deploy, to which environment, from the fixtures |
| `real_world_detection.rs`  | workflow shapes from public repositories that Deplyd once misread |
| `targets.rs`               | target labels, ignored jobs, the commit in a checkout log |
| `deploys.rs`               | targets and verdicts end to end                           |
| `merged_pull_requests.rs`  | grouping commits under the pull request that merged them  |
| `watchers.rs`, `startup.rs` | watcher records, and the startup files for each platform |

### Binary tests

Binary tests are in [`crates/deplyd/tests`](../crates/deplyd/tests/). They start the
built `deplyd` as a process, the way a person runs it, and check what it prints and
its exit code. The table lists each file and what it covers.

| File           | Covers                                                             |
|----------------|--------------------------------------------------------------------|
| `cli.rs`       | a table of cases: a fixture, the arguments, and text that must or must not appear |
| `report.rs`    | the report with the stub GitHub: wording, exit codes and JSON      |
| `watch.rs`     | the watch loop, its events and its exits                           |
| `readme.rs`    | claims in the README and the docs, checked against the binary      |
| `tutorials.rs` | the example output on the tutorial and guide pages                 |

### Guard tests

Guard tests are in [`crates/deplyd-gateway/tests`](../crates/deplyd-gateway/tests/).
They prove the read-only promise from [Read-only](read-only.md). Each one asserts a
refusal. The table lists each file and what it covers.

| File                 | Covers                                                          |
|----------------------|-----------------------------------------------------------------|
| `guard_git.rs`       | allowed git verbs given a writing argument                      |
| `guard_source.rs`    | no code outside the gateway starts a process or removes a file  |
| `guard_selfcheck.rs` | `deplyd check` detects a broken guard                           |
| `guard_sandbox.rs`   | the sandbox cannot reach a remote, and no test starts git outside it |
| `hook_runner.rs`     | a bad hook cannot hang or crash a watcher                       |
| `tidy.rs`            | the one place Deplyd deletes a file refuses every other path    |

The same folder also holds `gh_lookup.rs`, which tests how Deplyd finds `gh` and
turns a remote URL into a web link.

## Adding a test

- A workflow that Deplyd misreads: add a fixture, or a cut-down workflow to
  `real_world_detection.rs`.
- A wrong verdict: add a case to `deploys.rs`, with the commits in a sandbox and the
  runs in the stub GitHub.
- Wrong output or a wrong exit code: add a case to `report.rs`, or a row to the
  table in `cli.rs`.
- A test that needs git starts it through the sandbox. `guard_sandbox.rs` fails if a
  test starts it any other way.

[< README](../README.md)
