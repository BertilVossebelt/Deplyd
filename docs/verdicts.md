# Verdicts

How Deplyd decides what is deployed, from the runs it reads to the verdict on a change.

## The deployed commit

Per environment, Deplyd reads the newest runs of each deploy workflow, 15 by default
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

## Target state

A target is `DEPLYD` unless one of these makes it `UNCERTAIN`:

- a newer run for that target is queued, in progress, failed, or was cancelled after it
  started
- the commit could not be read exactly: the log checked out several commits, the log
  is gone, or the deployment record names another commit
- a step failed in a job that still succeeded, through `continue-on-error`
- the `verify` endpoint names another commit

A target is `VERIFIED` when the `verify` endpoint names exactly one commit, and it is
the deployed one. A server that cannot be reached leaves the target `DEPLYD`.

Skipped steps are shown as a warning. They do not change the state: a skipped step
usually does not mean the target was not deployed. See [Output](output.md#per-target).

## A change

For `status pr` and `status commit`:

1. **Merge commit.** For a pull request, GitHub names the merge commit. When it cannot
   be asked, Deplyd looks for a commit on the default branch whose subject ends with
   `(#N)`, the shape of a squash merge.
2. **Targets.** The files the change touched decide which targets it concerns: those
   whose scope covers one of them. No target at all gives `NOT COVERED`.
3. **Per target.** When the change is an ancestor of the deployed commit, Deplyd looks
   for a revert between the two: a `This reverts commit <sha>` line or a
   `Revert "<subject>"` commit. Found gives `REVERTED`, otherwise `DEPLYD`. A revert
   that was itself reverted does not count.
4. **Copies.** When the change is not an ancestor, Deplyd looks for the same change
   under another commit: a `(cherry picked from commit <sha>)` line, or the same patch
   according to `git cherry`. Found gives `DEPLYD as a copy`, otherwise `NOT DEPLYD`.
   A reverted copy gives `REVERTED`. A copy with another subject is found by its patch
   only. Deplyd then has no commit to check for reverts, and the report warns.
   When an earlier deploy of that target did contain the change, the report says when
   it was live.
5. **Overall.** One `REVERTED` target makes the change `REVERTED`. When every target has
   it, the change is `DEPLYD`, or `VERIFIED` when every target is verified. Otherwise it
   is `NOT DEPLYD`. A deployed change on an `UNCERTAIN` target exits `7`, not `0` or `1`.

## Lists in `status`

- **Changes** are the commits in each target's deployed commit, within its scope, up
  to 200 back per target (`--depth`).
- **Pending** are the commits on the default branch that are not in the deployed commit
  yet, within the target's scope. Deplyd fetches first, so the list is current.

[< README](../README.md)
