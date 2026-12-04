# All verdicts

This page lists every verdict Deplyd can give, and every reason it can give with it.
Use it to look up what a verdict or a reason in a report means.
[Verdicts](verdicts.md#the-verdict) explains how Deplyd picks one.

## The scale

The verdicts form one scale, from most to least sure that the change is live. The
report prints the verdict per target and for the change, and `--json` gives it as
`status`. [Scripting](scripting.md#exit-codes) lists the exit code of each.


| Verdict       | JSON          | Meaning                                                              |
|---------------|---------------|----------------------------------------------------------------------|
| `VERIFIED`    | `verified`    | `DEPLYD`, and the server says it runs the deployed commit            |
| `DEPLYD`      | `deplyd`      | in the deployed commit, and the evidence is clean and complete       |
| `LIKELY`      | `likely`      | in the deployed commit, but Deplyd may have missed some information  |
| `UNCERTAIN`   | `uncertain`   | the evidence conflicts, so it may or may not be live                 |
| `UNKNOWN`     | `unknown`     | Deplyd could not look, for example because a git read failed         |
| `UNLIKELY`    | `unlikely`    | not in the deployed commit, but Deplyd may have missed some information |
| `NOT DEPLYD`  | `not-deplyd`  | not in the deployed commit, and the evidence is clean and complete   |
| `NOT COVERED` | `not-covered` | not on the scale: no target deploys a file the change touched        |

`DEPLYD` means the commit shipped. A later commit touching the same files is listed
underneath rather than judged.

## Reasons

Every verdict comes with one or more reasons, in the report and in the `reasons`
field of `--json`. This table lists the cases, their verdicts and their reasons.

| Case                                              | Verdict                  | Reason                                                       |
|---------------------------------------------------|--------------------------|--------------------------------------------------------------|
| the change is in the deployed commit              | `DEPLYD`                 | `in a1b2c3d`                                                  |
| and the server runs the deployed commit           | `VERIFIED`               | `the server runs a1b2c3d`                                     |
| the branch it merged is in the deployed commit    | `DEPLYD`                 | `its merged branch, b2c3d4e, is in a1b2c3d`                   |
| a copy of it is in the deployed commit            | `DEPLYD`                 | `as a copy, b2c3d4e`                                          |
| a copy found by its patch only                    | `LIKELY`                 | `a copy found by its patch only, so its reverts cannot be checked` |
| the change is not in the deployed commit          | `NOT DEPLYD`             | `not in a1b2c3d`                                              |
| an earlier deploy did have it                     | `NOT DEPLYD` or `UNLIKELY` | `was live in b2c3d4e, deployed by run 4711`                 |
| it was reverted                                   | `NOT DEPLYD`             | `reverted by b2c3d4e`                                         |
| the copy of it was reverted                       | `NOT DEPLYD`             | `a copy, b2c3d4e, was reverted by c3d4e5f`                    |
| the pull request is not merged                    | `NOT DEPLYD`             | `not merged, still open` or `closed without merging`          |
| the change touched no files                       | `NOT COVERED`            | `the change touched no files`                                 |
| it was partly reverted                            | `UNCERTAIN`              | `partly reverted by b2c3d4e`                                  |
| the run log names several commits                 | `UNCERTAIN`              | `the job checked out 2 different commits; using the first`    |
| the deployment record names another commit        | `UNCERTAIN`              | `the deployment record names b2c3d4e5f instead; the branch may have moved mid-deploy` |
| a step failed, and the change is in the commit    | `UNCERTAIN`              | `step Ship failed`                                            |
| the server runs a commit that disagrees           | `UNCERTAIN`              | `the server runs b2c3d4e`                                     |
| a newer run disagrees, or its commit is unknown   | `UNCERTAIN`              | `run 4712 failed`, `run 4712 in progress`                     |
| the commit came from the deployment record        | `LIKELY` or `UNLIKELY`   | `the run log could not name the commit, so this is what the deployment was created for` |
| the commit came from elsewhere in the run log     | `LIKELY` or `UNLIKELY`   | `no checkout line found for this job; this commit was taken from elsewhere in the run log` |
| the newest run could not be read                  | `LIKELY` or `UNLIKELY`   | `run 4712 could not be read, so this is run 4711`             |
| the pull request was found by its subject         | `LIKELY` or `UNLIKELY`   | `found by its subject, as GitHub could not be asked`          |
| a target that may cover it was not found          | `UNLIKELY`               | `WORKER was not deployed in the runs read`                    |
| the change's files could not be read              | `UNLIKELY` when not in it | `the change's files could not be read, so it may be outside this target` |
| no run of a target could be read                  | `UNKNOWN`                | `run 4712 has no readable log, and no deployment record names a commit this clone has` |
| a git read failed                                 | `UNKNOWN`                | `git could not answer, so this target could not be judged`    |
| the merge commit is not in your clone             | `UNKNOWN`                | `the merge commit a1b2c3d is not in this clone: fetch, then run again` |
| the deployed commit is not in your clone          | `UNKNOWN`                | `commit a1b2c3d4e is not in this clone; try fetching`         |
| no such pull request, and no commit names it      | `UNKNOWN`                | `no such pull request, or no access to it`                    |
| no such commit in your clone, for `status commit` | `UNKNOWN`                | `no such commit in this clone`                                |
| no target deploys the files                       | `NOT COVERED`            | `no target deploys docs/setup.md`                             |

A server that cannot be reached adds the reason `the server could not be read`, with
the cause after it, and
does not change the verdict.


[< Reference](reference.md)
