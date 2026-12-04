# Verdicts

A verdict is Deplyd's answer to "is this deployed?". This page explains how Deplyd
reaches it, so you can tell why a report says what it says.

Deplyd reaches a verdict in three steps. First Deplyd finds the
[deployed commit](concepts.md#deployed-commit) of each target. Then it gives each
target a [state](concepts.md#state). Last, for `status pr` and `status commit`, it
checks if the [change](concepts.md#change) is in the deployed commit. That gives the
[verdict](concepts.md#verdict).

![From deploy runs to a verdict](images/diagrams/verdict-steps-light.svg#only-light)
![From deploy runs to a verdict](images/diagrams/verdict-steps-dark.svg#only-dark)

## The deployed commit

Deplyd finds the deployed commit in your deploy runs on GitHub. Per environment, it
reads the newest 15 runs of each deploy workflow by default
(`--look-back`, `lookBack`). Deploys recorded as GitHub Deployments, like Vercel's, are
read too.

- The successful run that finished last and contains a target decides its commit. The job itself
  must have succeeded as well.
- The commit is the run's own ref. When the workflow checks out a ref from an input or
  calls another workflow, the run's ref says nothing, so Deplyd reads the commit that
  `actions/checkout` printed in the job's log. When that log is gone, it falls back to
  the deployment record.
- The commit is compared with GitHub's deployment record for that run. When they
  differ, the branch may have moved during the deploy.
- Reading stops per workflow: after three runs of a workflow add no new target, and
  no target is still missing, Deplyd reads no more of its runs. Older runs cannot change a target that is already found,
  only add a new one. After three runs without one, another is unlikely, and each run
  read costs rate limit and time. Counting per workflow means a workflow that deploys
  often cannot stop the reading before one that deploys rarely is read. The output
  says when it stopped early.
- When the newest run of a target cannot be read, for example because its log is gone
  and no deployment record names its commit, Deplyd uses the run before it. The target
  state is then `UNCERTAIN`, and the report names the run it could not read. When no
  run of the target can be read, Deplyd shows no target block for it, and its verdict
  is `UNKNOWN`.

> [!NOTE]
> **Why read the checkout log?**
> When a workflow deploys a ref from an input, or calls another workflow, the run's
> own ref says nothing about what was deployed. The job's `actions/checkout` log
> does. Deplyd keeps the commit it read from the log of a finished run. The cost is
> that GitHub deletes logs after the retention period. For a run Deplyd had not read
> before that, it uses the deployment record, or else an older run it can still read.
> The target state is then `UNCERTAIN`. When no run of the target can be read, the
> verdict for that target is `UNKNOWN`.

## Target state

A deploy run can succeed and still leave doubt, for example when a newer run failed
right after it. The state says how much Deplyd trusts the deployed commit, and
`status` shows it in each target block. The state does not decide the verdict by
itself: [step 6](#the-verdict) says which doubts lower a verdict, and how far.

Deplyd checks the doubts first. Only a target without doubt can become `VERIFIED`:

![How a target gets its state](images/diagrams/target-state-light.svg#only-light)
![How a target gets its state](images/diagrams/target-state-dark.svg#only-dark)

A target is `DEPLYD` unless one of these makes it `UNCERTAIN`:

- a newer run for that target is queued, in progress, failed, or was cancelled after it
  started
- the commit could not be read exactly. That is when the log checked out several
  commits, when the log is gone, when the commit came from elsewhere in the log, or
  when the deployment record names another commit
- a step failed in a job that still succeeded, through `continue-on-error`
- the `verify` endpoint names another commit
- the newest run of the target could not be read, so an older run decided its commit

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
   `(#N)`, the shape of a squash merge. That is missing information about which change
   is judged. A pull request that is not merged is `NOT DEPLYD`. One that GitHub does
   not know and no commit names, or a merge commit that is not in your clone, is
   `UNKNOWN`.
2. **Targets.** The files the change touched decide which targets it concerns: those
   whose scope covers one of them. No target at all gives `NOT COVERED`. A target
   that was left out because it was not deployed in the runs read can still cover the
   change, so it counts as `UNLIKELY`. A target of which no run could be read is
   `UNKNOWN`, because Deplyd cannot tell what it deployed.
3. **Merged branch.** A merge commit can be missing from the deployed commit while the
   branch it merged is there. This happens when the same branch reached the deployed
   branch through a second pull request, and the branch of the first merge was reset.
   When the merge commit is not an ancestor but its second parent is, Deplyd judges
   that commit, the last commit of the merged branch, in step 4.
4. **Per target.** When the change is an ancestor of the deployed commit, Deplyd looks
   for a revert between the two. A revert has a `This reverts commit <sha>` line or a
   `Revert "<subject>"` subject. A revert with that subject that names another
   commit does not count. A revert of a merge also reverts the commits that the
   merge brought in. Deplyd then compares the files of the revert with the files of
   the change in the target's scope:
    - The revert changes all of them: the change is not in the deployed commit, and
      the report names the revert as `reverted by <sha>`.
    - The revert changes some of them: that is a conflict, and the report names the
      revert as `partly reverted by <sha>`.
    - The revert changes none of them: the revert does not count for this target.

   With no revert, the change is in the deployed commit. A revert that was itself
   reverted does not count. When a copy of the change came in again after its revert,
   as described in step 5, the change is in the deployed commit as a copy.
5. **Copies.** When neither the change nor its merged branch is an ancestor, Deplyd
   looks for the same change under another commit. A copy has a
   `(cherry picked from commit <sha>)` line, or the same patch according to
   `git cherry`. When Deplyd finds one, the change is in the deployed commit,
   otherwise it is not. Reverts of the copy follow the rules of step 4. A copy with
   another subject is found by its patch only. Deplyd then has no commit to check for
   reverts, which is missing information.
   When the deploy before the current one contained the change, the report says when
   it was live.
6. **Doubts.** Steps 3 to 5 say if the change is in the deployed commit: `DEPLYD` or
   `NOT DEPLYD`. A doubt can lower that verdict. Each doubt is one of two kinds:
    - **Missing information** turns `DEPLYD` into `LIKELY` and `NOT DEPLYD` into
      `UNLIKELY`. Examples are a commit taken from the deployment record, or a newest
      run that could not be read.
    - **A conflict** turns either into `UNCERTAIN`. Examples are a partial revert, or
      a deployment record that names another commit than the log. When a target has
      both kinds, the conflict wins.

   A newer run or the server only causes a conflict when it disagrees with the
   deployed commit about the change, or when its commit is unknown. A failed step
   causes a conflict whenever the change is in the deployed commit. The server running another commit that
   also has the change casts no doubt. When the server confirms the deployed commit,
   doubts about which commit was deployed no longer count, and `DEPLYD` becomes
   `VERIFIED`. A conflict still gives `UNCERTAIN`, even when the server confirms the
   commit. A git read that fails while Deplyd judges the target makes it
   `UNKNOWN`.
7. **Overall.** The change gets the lowest verdict of its targets, in the order of
   [All verdicts](all-verdicts.md#the-scale). `DEPLYD` on one target and `UNKNOWN` on another
   gives `UNKNOWN`. One `NOT DEPLYD` target makes the change `NOT DEPLYD`, because the
   change is then missing from that target.

Steps 3 to 6 decide the verdict for each target:

![How Deplyd decides the verdict for one target](images/diagrams/verdict-light.svg#only-light)
![How Deplyd decides the verdict for one target](images/diagrams/verdict-dark.svg#only-dark)

## Lists in `status`

`status` gives no verdict on one change. It lists what is live and what is still on
its way, per target:

- **Changes** are the commits in each target's deployed commit, within its scope, up
  to 200 back per target (`--depth`).
- **Pending** are the commits on the default branch that are not in the deployed commit
  yet, within the target's scope. Deplyd fetches first, so the list is current.

[< README](../README.md)
