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

Files: [`parse_workflow_yaml.rs`](../crates/deplyd-core/tests/parse_workflow_yaml.rs),
[`parse_workflow_yaml_odd_input.rs`](../crates/deplyd-core/tests/parse_workflow_yaml_odd_input.rs),
[`find_deploy_jobs_collected_fixtures.rs`](../crates/deplyd-core/tests/find_deploy_jobs_collected_fixtures.rs),
[`find_deploy_jobs_beyond_powershell.rs`](../crates/deplyd-core/tests/find_deploy_jobs_beyond_powershell.rs),
[`find_deploy_jobs_public_repositories.rs`](../crates/deplyd-core/tests/find_deploy_jobs_public_repositories.rs),
[`name_targets_and_read_checkout_log.rs`](../crates/deplyd-core/tests/name_targets_and_read_checkout_log.rs).

### Verdicts follow reverts, copies and rollbacks

The tests check that a change inside the deployed commit is live and a change after
it is not. A reverted change is reported as reverted, and a revert of that revert
leaves the change live. A cherry-picked copy is found by its trailer or by its
patch. A rollback by re-running an older deploy is reported as what is live. The
commits of a merged pull request are grouped under that pull request.

Files: [`deployed_commits_and_verdicts/`](../crates/deplyd-core/tests/deployed_commits_and_verdicts/),
[`group_merged_pull_requests.rs`](../crates/deplyd-core/tests/group_merged_pull_requests.rs),
[`command_output/`](../crates/deplyd/tests/command_output/).

### A failed read is not reported as a no

When git or GitHub does not answer, Deplyd reports a missed read or `UNKNOWN`. It does not report "not deployed" or an empty history. When the job log
and the deployment record name different commits, the target becomes `UNCERTAIN`.

Files: [`deployed_commits_and_verdicts/`](../crates/deplyd-core/tests/deployed_commits_and_verdicts/),
[`command_output/`](../crates/deplyd/tests/command_output/).

### The text report, the JSON and the exit code agree

The tests run the binary and check the wording, the exit code for each verdict,
and that the JSON gives the same verdict as the text. With `--json`, the JSON is
the only output on stdout. Names and titles from a repository cannot send terminal
escape sequences.

Files: [`command_output/`](../crates/deplyd/tests/command_output/),
[`typed_commands.rs`](../crates/deplyd/tests/typed_commands.rs).

### A watch reports the right events and stops correctly

The tests check that a watch stops at once when the change is already live, and
gives up when its time runs out. Bad durations and too-short intervals are refused
before anything is fetched. Other tests check the watcher records: when a watcher
counts as running, lost or stopped. They also check the files that start a watcher
at login on each platform.

Files: [`watch_command.rs`](../crates/deplyd/tests/watch_command.rs),
[`watcher_records.rs`](../crates/deplyd-core/tests/watcher_records.rs),
[`startup_items.rs`](../crates/deplyd-core/tests/startup_items.rs).

### The read-only guards refuse writes

The tests check that the git gateway refuses a writing argument on an allowed verb,
such as `fetch --prune`. They check that no code outside the gateway starts a
process or removes a file, and that `deplyd check` passes on an intact build and runs every check. Removing a
finished watcher's files refuses paths outside its own directory. The tests
assert refusals, and that ordinary reads still pass. No test runs a dangerous call to
find out if it works.

Files: [`guard_git_refusals.rs`](../crates/deplyd-gateway/tests/guard_git_refusals.rs),
[`guard_source_audit.rs`](../crates/deplyd-gateway/tests/guard_source_audit.rs),
[`guard_check_the_guard.rs`](../crates/deplyd-gateway/tests/guard_check_the_guard.rs),
[`remove_finished_watcher.rs`](../crates/deplyd-gateway/tests/remove_finished_watcher.rs).

### A bad hook cannot stop a watcher

The tests run hook scripts that never finish, never read their input or print a
large amount of output. The watcher stops such a hook and keeps running. A hook
file that does not exist is reported by name.

Files: [`run_hook_program.rs`](../crates/deplyd-gateway/tests/run_hook_program.rs).

### The docs match the binary

The tests compare the command list in the README and the docs with the binary. They
check that every exit code is on the Exit codes page, and that every row of
`deplyd check` is on the Read-only page. Other tests build the repository
that a tutorial is written against, run the commands on the page, and compare the
output with the page.

Files: [`docs_claims_match_the_binary.rs`](../crates/deplyd/tests/docs_claims_match_the_binary.rs),
[`docs_example_output_matches_the_binary.rs`](../crates/deplyd/tests/docs_example_output_matches_the_binary.rs).

### Repository addresses give the right links

The tests check that a remote URL gives the owner and repository name, and that the
web link keeps an enterprise host and leaves out an SSH port.

Files: [`find_github_token.rs`](../crates/deplyd-gateway/tests/find_github_token.rs).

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

![How a fixture, the sandbox and the stub GitHub work together in a test](images/diagrams/sandbox-light.svg#only-light)
![How a fixture, the sandbox and the stub GitHub work together in a test](images/diagrams/sandbox-dark.svg#only-dark)

The stub GitHub has two forms:

- For tests of the verdict engine, it is a `Transport` built in code
  (`StubGitHub` in [`deplyd-core/tests/support`](../crates/deplyd-core/tests/support/mod.rs)).
- For tests of the binary, it is a folder of files that `DEPLYD_STUB_DIR` points to
  ([`test_stubs.rs`](../crates/deplyd/src/report_inputs/test_stubs.rs)). Release builds ignore this variable.

## Kinds of tests

The suite has four kinds of tests. The table lists what each kind tests and where it
lives.

| Kind         | Tests                                              | Folder                     |
|--------------|----------------------------------------------------|----------------------------|
| Unit tests   | one module alone                                   | a `_tests.rs` file next to the module |
| Engine tests | the verdict engine, with a sandbox and the stub GitHub | `crates/deplyd-core/tests` |
| Binary tests | the built `deplyd`, run as a process               | `crates/deplyd/tests`      |
| Guard tests  | the read-only promise                              | `crates/deplyd-gateway/tests` |

### Unit tests

Unit tests sit in their own file next to the module or folder they test, named after
it with `_tests` added. For example, `github_time_to_local_time_tests.rs` tests turning a
GitHub timestamp into local time. They test one module alone, such as reading the
commit from a `verify` response.

### Engine tests

Engine tests are in [`crates/deplyd-core/tests`](../crates/deplyd-core/tests/). They
run the verdict engine against a sandbox and the stub GitHub. The table lists each
file or folder and what it covers.

| File | Covers |
|------|--------|
| `parse_workflow_yaml.rs` | the YAML reader, on the shapes workflows are written in |
| `parse_workflow_yaml_odd_input.rs` | YAML the reader was not written for |
| `find_deploy_jobs_collected_fixtures.rs`, `find_deploy_jobs_beyond_powershell.rs` | which workflows deploy, to which environment, from the fixtures |
| `find_deploy_jobs_public_repositories.rs` | workflow shapes from public repositories that Deplyd once misread |
| `name_targets_and_read_checkout_log.rs` | target labels, ignored jobs, the commit in a checkout log |
| `deployed_commits_and_verdicts/` | targets and verdicts end to end, one file per subject, such as reverts or copies |
| `group_merged_pull_requests.rs` | grouping commits under the pull request that merged them |
| `watcher_records.rs`, `startup_items.rs` | watcher records, and the startup files for each platform |

### Binary tests

Binary tests are in [`crates/deplyd/tests`](../crates/deplyd/tests/). They start the
built `deplyd` as a process, the way a person runs it, and check what it prints and
its exit code. The table lists each file or folder and what it covers.

| File | Covers |
|------|--------|
| `typed_commands.rs` | a table of cases: a fixture, the arguments, and text that must or must not appear |
| `command_output/` | the report with the stub GitHub: wording, exit codes and JSON, one file per topic |
| `watch_command.rs` | the watch loop, its events and its exits |
| `docs_claims_match_the_binary.rs` | claims in the README and the docs, checked against the binary |
| `docs_example_output_matches_the_binary.rs` | the example output on the tutorial and guide pages |

### Guard tests

Guard tests are in [`crates/deplyd-gateway/tests`](../crates/deplyd-gateway/tests/).
They prove the read-only promise from [Read-only](read-only.md). Some assert a
refusal, the others that the guards are in place. The table lists each file and what it covers.

| File | Covers |
|------|--------|
| `guard_git_refusals.rs` | allowed git verbs given a writing argument |
| `guard_source_audit.rs` | no code outside the gateway starts a process or removes a file |
| `guard_check_the_guard.rs` | `deplyd check` passes on an intact build and runs every check |
| `guard_sandbox_has_no_remote.rs` | the sandbox cannot reach a remote, and no test starts git outside it |
| `run_hook_program.rs` | a bad hook cannot hang or crash a watcher |
| `remove_finished_watcher.rs` | removing a finished watcher's files refuses every other path |

The same folder also holds `find_github_token.rs`, which tests how Deplyd finds `gh`
and turns a remote URL into a web link.

## Adding a test

- A workflow that Deplyd misreads: add a fixture, or a cut-down workflow to
  `find_deploy_jobs_public_repositories.rs`.
- A wrong verdict: add a case to a file in `deployed_commits_and_verdicts/`, with the commits in a sandbox and the
  runs in the stub GitHub.
- Wrong output or a wrong exit code: add a case to a file in `command_output/`, or a row
  to the table in `typed_commands.rs`.
- A test that needs git starts it through the sandbox. `guard_sandbox_has_no_remote.rs` fails if a
  test starts it any other way.

[< README](../README.md)
