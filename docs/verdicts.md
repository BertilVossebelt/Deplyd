# Verdicts

A verdict is Deplyd's answer to "is this deployed?". This page explains how Deplyd
reaches it, so you can tell why a report says what it says.

Deplyd reaches a verdict in three steps. First Deplyd finds the
[deployed commit](concepts.md#deployed-commit) of each target. Then it gives each
target a [state](concepts.md#state). Last, for `status pr` and `status commit`, it
checks if the [change](concepts.md#change) is in the deployed commit. That gives the
[verdict](concepts.md#verdict).

```mermaid
flowchart LR
    runs[(deploy runs)] --> commit["<b>Deployed commit</b><br/>per target"]
    commit --> state["<b>State</b><br/>DEPLYD, VERIFIED or UNCERTAIN"]
    change([your change]) --> verdict
    state --> verdict["<b>Verdict</b><br/>per target, then overall"]
```

## The deployed commit

Deplyd finds the deployed commit in your deploy runs on GitHub. Per environment, it
reads the newest 15 runs of each deploy workflow by default
(`--look-back`, `lookBack`). Deploys recorded as GitHub Deployments, like Vercel's, are
read too.

- The newest successful run that contains a target decides its commit. The job itself
  must have succeeded as well.
- The commit is the run's own ref. When the workflow checks out a ref from an input or
  calls another workflow, the run's ref says nothing, so Deplyd reads the commit that
  `actions/checkout` printed in the job's log. When that log is gone, it falls back to
  the deployment record.
- The commit is compared with GitHub's deployment record for that run. When they
  differ, the branch may have moved during the deploy.
- Reading stops when every target is found and three more runs add no new target.
  Older runs cannot change a target that is already found, only add a new one. After
  three runs without one, another is unlikely, and each run read costs rate limit and
  time. The output says when it stopped early.

> [!NOTE]
> **Why read the checkout log?**
> When a workflow deploys a ref from an input, or calls another workflow, the run's
> own ref says nothing about what was deployed. The job's `actions/checkout` log
> does. The cost is that GitHub deletes logs after the retention period. Past that,
> the target is `UNCERTAIN`.

## Target state

A deploy run can succeed and still leave doubt, for example when a newer run failed
right after it. The state says how much Deplyd trusts the deployed commit. Every
verdict on that target inherits it.

Deplyd checks the doubts first. Only a target without doubt can become `VERIFIED`:

```mermaid
flowchart LR
    run(["newest successful<br/>deploy run"]) --> doubt{"anything that<br/>casts doubt?"}
    doubt -->|yes| uncertain([UNCERTAIN])
    doubt -->|no| verify{"server confirms<br/>the commit?"}
    verify -->|yes| verified([VERIFIED])
    verify -->|"no verify set,<br/>or no answer"| deplyd([DEPLYD])
```

A target is `DEPLYD` unless one of these makes it `UNCERTAIN`:

- a newer run for that target is queued, in progress, failed, or was cancelled after it
  started
- the commit could not be read exactly. That is when the log checked out several
  commits, when the log is gone, or when the deployment record names another commit
- a step failed in a job that still succeeded, through `continue-on-error`
- the `verify` endpoint names another commit

A target is `VERIFIED` when the `verify` endpoint names exactly one commit, and it is
the deployed one. A server that cannot be reached leaves the target `DEPLYD`.

Skipped steps are shown as a warning. They do not change the state: a skipped step
usually does not mean the target was not deployed. See [Output](output.md#per-target).

## The verdict

`status pr` and `status commit` ask about one change. A pull request can be squashed,
cherry-picked, rebased or reverted on its way to a server, so finding its commit in the
deployed commit is not enough. Deplyd takes these steps:

> [!NOTE]
> **Why is ancestry not enough?**
> A change is in a deploy when its commit is an ancestor of the deployed commit. But
> a revert of the change can be an ancestor too, and a cherry-picked copy is not an
> ancestor at all. So Deplyd also looks for reverts and copies before it gives a
> verdict.

1. **Merge commit.** For a pull request, GitHub names the merge commit. When it cannot
   be asked, Deplyd looks for a commit on the default branch whose subject ends with
   `(#N)`, the shape of a squash merge.
2. **Targets.** The files the change touched decide which targets it concerns: those
   whose scope covers one of them. No target at all gives `NOT COVERED`.
3. **Per target.** When the change is an ancestor of the deployed commit, Deplyd looks
   for a revert between the two. A revert has a `This reverts commit <sha>` line or a
   `Revert "<subject>"` subject. A revert of a merge also reverts the commits that the
   merge brought in. Deplyd then compares the files of the revert with the files of
   the change in the target's scope:
    - The revert changes all of them: the target is `REVERTED`.
    - The revert changes some of them: the target is `DEPLYD`, but uncertain, and the
      report names the revert as `partly reverted by <sha>`.
    - The revert changes none of them: the revert does not count for this target.

   With no revert, the target is `DEPLYD`. A revert that was itself reverted does not
   count.
4. **Copies.** When the change is not an ancestor, Deplyd looks for the same change
   under another commit. A copy has a `(cherry picked from commit <sha>)` line, or the
   same patch according to `git cherry`. When Deplyd finds one, the target is
   `DEPLYD as a copy`, otherwise `NOT DEPLYD`. Reverts of the copy follow the rules of step 3. A copy with another subject is found by its patch
   only. Deplyd then has no commit to check for reverts, and the report warns.
   When an earlier deploy of that target did contain the change, the report says when
   it was live.
5. **Overall.** One `REVERTED` target makes the change `REVERTED`. When every target has
   the change, the change is `DEPLYD`, or `VERIFIED` when every target is verified.
   Otherwise it is `NOT DEPLYD`. When the change is deployed on an `UNCERTAIN` target,
   Deplyd exits with `7`, not `0` or `1`.

Steps 3 and 4 decide the verdict for each target:

```mermaid
flowchart TD
    ancestor{"change is an ancestor<br/>of the deployed commit?"}
    ancestor -->|yes| revert{"reverted before<br/>the deployed commit?"}
    revert -->|yes| reverted([REVERTED])
    revert -->|no| deplyd([DEPLYD])
    ancestor -->|no| copy{"a copy, cherry-picked<br/>or rebased, is there?"}
    copy -->|no| notdeplyd([NOT DEPLYD])
    copy -->|yes| copyrevert{"copy reverted?"}
    copyrevert -->|yes| reverted2([REVERTED])
    copyrevert -->|no| ascopy(["DEPLYD#160;as#160;a#160;copy"])
```

## All verdicts

The report prints the verdict per target, and `--json` gives it as `status`.
[Scripting](scripting.md#exit-codes) lists the exit code of each.

| Verdict                | JSON                     | Meaning                                                        |
|------------------------|--------------------------|----------------------------------------------------------------|
| `VERIFIED`             | `verified`               | in the deployed commit, and the server runs that commit        |
| `DEPLYD`               | `deplyd`                 | in the deployed commit                                         |
| `DEPLYD as a copy`     | `deplyd-as-copy`         | the commit is absent, but the same change is there, cherry-picked or rebased. Per target only |
| `REVERTED`             | `reverted`               | it shipped, then was undone before the deployed commit         |
| `NOT DEPLYD`           | `not-deplyd`             | neither the commit nor a copy of it is in the deployed commit  |
| `NOT MERGED`           | `not-merged`             | still open, or closed without merging                          |
| `NOT COVERED`          | `not-covered`            | it changed no path any target covers                           |
| not found              | `not-found`              | no such pull request, or no access to it                       |
| not in your clone      | `commit-missing-locally` | the merge commit is not in your local clone. Fetch, then try again |

`DEPLYD` means the commit shipped. A later commit rewriting the same lines is listed
underneath rather than judged.

## Lists in `status`

`status` gives no verdict on one change. It lists what is live and what is still on
its way, per target:

- **Changes** are the commits in each target's deployed commit, within its scope, up
  to 200 back per target (`--depth`).
- **Pending** are the commits on the default branch that are not in the deployed commit
  yet, within the target's scope. Deplyd fetches first, so the list is current.

[< README](../README.md)
