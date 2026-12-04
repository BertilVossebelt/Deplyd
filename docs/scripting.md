# Scripting

`status` and `watch` can give a script the same answers they show a person. This page is the reference
for both ways a script reads the answer. The exit code answers one yes-or-no question
and needs no parsing. JSON gives the full report, for `jq` or your own code.

To wait for a deploy in a CI job, see [Wait for a deploy in CI](ci.md).

## Exit codes

`status pr` and `status commit` end with an exit code that matches their verdict.
The text report still prints, so a person reading the CI log sees why:

```bash
deplyd status pr 412 --environment production
[ $? -le 1 ] || echo "not deployed"
```

| Exit | Verdict                                   |
|------|-------------------------------------------|
| `0`  | `VERIFIED`                                |
| `1`  | `DEPLYD`                                  |
| `2`  | none: Deplyd could not run                |
| `3`  | `NOT DEPLYD` or `NOT COVERED`             |
| `7`  | `LIKELY`                                  |
| `8`  | `UNCERTAIN`                               |
| `9`  | `UNLIKELY`                                |
| `10` | `UNKNOWN`                                 |

[All verdicts](all-verdicts.md) explains what each verdict means.

`0` and `1` both mean deployed. `1` is the normal answer: Deplyd found the change in
the deployed commit, but nothing on the server confirmed the commit is running.
`0` needs the server to confirm it, which only happens for targets that have `verify`
set (see [Verify against your server](verify.md)).

`7` means probably deployed: the evidence is clean, but Deplyd may have missed some
information, for example because the newest run of a target could not be read. `8`
means the evidence conflicts, and `10` means Deplyd could not look. Which codes your
script accepts is your choice.
[Verdicts](verdicts.md#the-verdict) explains how Deplyd picks each one.

`deplyd status` exits `0` whenever it could answer at all, because it answers no
yes-or-no question. Read its JSON instead.

## JSON

Use JSON when one exit code is not enough: to list changes, to show which target runs
which commit, or to build your own message. Add `--json` to a command and it prints
JSON and nothing else: one document, or for `watch` one event per line. The document holds the same verdicts as the text
report, so a script and a person never get different answers.

> [!NOTE]
> **Why are they always the same?**
> The verdict engine returns data and never prints. The text report prints that
> data, `--json` serialises it, and the exit code comes from it too.

For example, these commands list your live changes, and print the verdict for pull
request 412:

```bash
deplyd status --json | jq -r '.changes[] | "\(.id) \(.title)"'
deplyd status pr 412 --json | jq -r '.change.status'
```

Each command prints its own kind of document:

| Command                      | Document                                            |
|------------------------------|-----------------------------------------------------|
| `status`                     | what each target runs, and your changes in it       |
| `status pr`, `status commit` | the verdict for one change                          |
| `status run`                 | the changes one deploy run shipped, per target      |
| `watch`                      | one event per line, see [Hook events](hook-events.md) |

### Status

`deplyd status --json` answers two questions: what does each target run, and which of
your changes are in it. The document has one part per question, `targets` and
`changes`. Above them, `environment` is the environment Deplyd looked at, and `author`
is the person whose changes are listed (`null` with `--anyone`).

This is a real run on the repo of these docs, shortened to one change and to some of
the target fields. [All target fields](#targets) lists the rest:

```json
{
  "author": "BertilVossebelt",
  "environment": "github-pages",
  "targets": [
    {
      "label": "DEPLOY",
      "environment": "github-pages",
      "commit": "208c22f42c26d5261fe6a8d84d3fb9406786b71e",
      "state": "deplyd",
      "scope": ["docs", "README.md", ".github/workflows/publish-docs.yml"],
      "skipped": [],
      "runId": 46766625684,
      "runUrl": "https://github.com/BertilVossebelt/Deplyd/actions/runs/46766625684"
    }
  ],
  "changes": [
    {
      "label": "DEPLOY",
      "author": "Bertil Vossebelt",
      "id": "92e68d1",
      "title": "fix(docs): updated gif path",
      "commit": "92e68d1",
      "url": "https://github.com/BertilVossebelt/Deplyd/commit/92e68d1",
      "reverted": false
    }
  ]
}
```

#### Targets

Each entry in `targets` is one [target](concepts.md#target): which commit it runs,
which run deployed it, and how sure Deplyd is about it. Here the docs site is the only target, called `DEPLOY` after the
job in its workflow.

| Field    | Description                                               |
|----------|-----------------------------------------------------------|
| `label`  | the name of the target                                    |
| `commit` | the commit the target runs                                |
| `state`  | how sure Deplyd is: `verified`, `deplyd` or `uncertain`   |
| `runUrl` | the deploy run that put the commit there                  |

`state` is the field to check first. It is the [state](concepts.md#state) of the
target, in lowercase.

<details markdown>
<summary>All target fields</summary>

| Field          | Description                                                           |
|----------------|-----------------------------------------------------------------------|
| `label`        | the name of the target                                                |
| `environment`  | the environment of the target                                         |
| `commit`       | the commit the target runs                                            |
| `state`        | `verified`, `deplyd` or `uncertain`                                   |
| `exactCommit`  | `false` when the commit is a guess, or two sources disagree           |
| `commitSource` | where the commit came from, like `the run's own ref` or `the run log` |
| `corroborated` | `true` when a deployment record names the same commit. `false` can also mean Deplyd did not look |
| `scope`        | the paths the target covers; empty means everything                   |
| `skipped`      | steps the deploy run skipped                                          |
| `failedSteps`  | steps that failed in a job that still succeeded                       |
| `runId`        | the id of the deploy run                                              |
| `runUrl`       | the link to the deploy run                                            |
| `concerns`     | newer runs that are queued, in progress, waiting, pending, failed or cancelled part-way, each with `runId` and `state` |
| `server`       | what the `verify` endpoint said, absent without `verify`              |
| `stale`        | why an older run decided the commit, when the newest could not be read; absent otherwise |

</details>

#### Changes

`changes` lists your changes that are live, newest first. A change is a pull request,
or a commit pushed without one. A change that is live on several targets is listed
once, with the label `COMBINED`.

| Field      | Description                                                    |
|------------|----------------------------------------------------------------|
| `label`    | the target the change is live on                               |
| `id`       | `PR #412`, or the short sha of a commit without a pull request |
| `title`    | the title of the pull request or commit                        |
| `author`   | who made the change                                            |
| `commit`   | the commit of the change                                       |
| `url`      | the link to the pull request, or to the commit                 |
| `reverted` | `true` when a later commit undid the change                    |

### Verdict

`deplyd status pr 412 --json` and `deplyd status commit <ref> --json` answer one
question: is this change deployed? The answer is in `change`. The document also has
the same `targets` list as the status document, which this real run of
`deplyd status commit 92e68d1 --json` leaves out. The example is shortened:

```json
{
  "change": {
    "kind": "commit",
    "title": "fix(docs): updated gif path",
    "commit": "92e68d16d4eae0c9357dae18276b59629a2187fc",
    "environment": "github-pages",
    "status": "deplyd",
    "reasons": [],
    "targets": [
      {
        "label": "DEPLOY",
        "deployedCommit": "8ef2a68f85d757f48baf18805781d82afc0bddb9",
        "status": "deplyd",
        "reasons": ["in 8ef2a68"]
      }
    ]
  }
}
```

#### Change

`status` is the verdict, and holds the same answer as the exit code. It is the lowest
verdict of the targets. `reasons` says why, when the reason is about the change itself
rather than one target, for example `not merged, still open`.

| Field         | Description                                                |
|---------------|------------------------------------------------------------|
| `kind`        | `pullRequest` or `commit`                                  |
| `number`      | the pull request number, absent for a commit               |
| `title`       | the title of the pull request or commit                    |
| `commit`      | the merge commit of the pull request, or the commit itself |
| `environment` | the environment Deplyd checked                             |
| `status`      | the verdict for the change, see below                      |
| `reasons`     | the reasons about the change itself, not about one target  |
| `targets`     | one verdict per target that covers the change              |

`status` is one of the verdicts in [All verdicts](all-verdicts.md), in its JSON
form. [Exit codes](#exit-codes) lists the exit code of each.

#### Per target

A pull request can touch the API and the website at once. Each of those targets
deploys on its own, so `change.targets` gives a verdict per target. Only targets that
cover a file of the change are listed, or every target when the change's files cannot
be read, plus targets that were left out because they
were not deployed in the runs read, and targets of which no run could be read. Their
`deployedCommit` is empty.

| Field            | Description                                            |
|------------------|--------------------------------------------------------|
| `label`          | the name of the target                                 |
| `deployedCommit` | the commit the target runs                             |
| `status`         | the verdict for this target                            |
| `reasons`        | why it got that verdict, the deciding one first        |

[All verdicts](all-verdicts.md) explains each `status`.

<details markdown>
<summary>All per-target fields</summary>

| Field          | Description                                                                 |
|----------------|-----------------------------------------------------------------------------|
| `reverts`      | the commits that undid the change, each with `commit` and `subject`         |
| `changedAfter` | the first later commit that touched the same files, with `commit` and `subject` |
| `wasLive`      | the earlier deploy that had the change, when the current one lacks it       |

</details>

[< README](../README.md)
