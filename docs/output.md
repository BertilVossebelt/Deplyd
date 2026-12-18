# Output

Deplyd does not guess. When there is
reasonable evidence that something does not line up, a target is `UNCERTAIN`, not
`DEPLYD`. A change that did not
ship is never reported as live.

## Reading a report

`deplyd status` prints one block per target, then your changes that are live:

```output
production  ·  2 targets

  API  services/api
  ✓ DEPLYD     7d3d3eb  2026-09-25 13:05  Merge pull request #412 from Deplyd/feature-412
    run        500

  WEB  services/web
  ✓ DEPLYD     2df76ed  2026-09-24 12:02  Merge pull request #410 from Deplyd/feature-410
    run        510
    skipped    Deploy web bundle
    pending    PR #414  feat(web): show the deployed sha in the footer
               PR #412  feat(api,web): paginate the invoice export

deplyd changes  ·  Bertil  1-4 of 4

  API       2026-09-25 10:20  PR #412  feat(api,web): paginate the invoice export
  API       2026-09-24 13:10  PR #411  feat(api): add invoice export endpoint
  API       2026-09-24 09:30  PR #410  feat(api): collapse duplicate deploy records
  API       2026-09-09 10:05  PR #401  feat(api): rotate the signing key on a schedule
```

| Line                              | Description                                                                 |
|-----------------------------------|-----------------------------------------------------------------------------|
| `production  ·  2 targets`        | the environment, and how many targets it has                                |
| `API  services/api`               | the target's label and the paths it covers, or `everything` without a scope |
| `✓ DEPLYD  7d3d3eb  2026-09-25 …` | the target's state, the commit it runs, when that deploy finished, and the commit's subject |
| `run 500`                         | the deploy run that shipped it, or `deployment` for a GitHub Deployment     |
| `skipped`                         | steps that run skipped                                                      |
| `pending`                         | merged changes that are not in the deployed commit yet                      |
| `deplyd changes  ·  Bertil  1-4 of 4` | the author, and which page of their live changes is shown. A `+` after the total means at least that many |
| `API  2026-09-25 10:20  PR #412 …` | the target a change went out with, when it was made, and the pull request  |

Each block is one [target](concepts.md#target). `✓` is good, `!` is a warning and `✗`
is bad.

Colour is off when the output goes to a file or a pipe, when the terminal has no
colour, or when `NO_COLOR` is set. Deplyd then prints plain ASCII: `+` for `✓`, `x`
for `✗` and `-` for `·`.

`deplyd status pr 412` prints the same target blocks, then the verdict per target:

```output
PR #412  paginate the invoice export
  merge      47a12b4

  API       ✓ DEPLYD       in 47a12b4
  WORKER    ! LIKELY       run 4712 could not be read, so this is run 4711
                           in 47a12b4
  WEB       ✗ NOT DEPLYD   not in 2dc7b94
```

The pull request is live on `API`. On `WORKER` it is in the deployed commit, but the
newest run could not be read. `WEB` still runs `2dc7b94`, which does not contain the
pull request. One `NOT DEPLYD` target makes the change `NOT DEPLYD`, so the command
exits `3`.

## Terms

### Per target

| Output      | Description                                                                   |
|-------------|-------------------------------------------------------------------------------|
| the date    | when that target finished deploying, not when the commit was written          |
| the state   | `DEPLYD`, `VERIFIED` or `UNCERTAIN`, see [State](concepts.md#state)           |
| `because`   | what made it uncertain: the run that failed, the run that could not be read, or the reading that did not hold |
| `server`    | the commit the version endpoint named, or why it could not be asked. Another commit than the deployed one shows under `because` |
| `skipped`   | steps the run skipped, as a warning. It does not change the target's state. More than 3 show as a count; `--show-skipped` lists them all |

A skipped step is a warning and not `UNCERTAIN`. Workflows can skip steps on purpose,
and a skip does not have to mean the target was not deployed. Marking each skip
`UNCERTAIN` would mark many successful deploys as uncertain. A skip still leaves a
little doubt, so Deplyd shows it as a warning.

### Per change

Each target gets one verdict line, followed by its reasons.

| Output          | Description                                                                 |
|-----------------|-----------------------------------------------------------------------------|
| the mark        | `✓` for `VERIFIED` and `DEPLYD`, `✗` for `NOT DEPLYD`, `!` for the rest     |
| the verdict     | the target's verdict, see [All verdicts](all-verdicts.md#the-scale)         |
| the reasons     | why it got that verdict, one per line, such as `in 7d3d3eb` or `reverted by b2c3d4e` |
| `changed after` | the first later commit that touched the same files, as information. It does not change the verdict |

When Deplyd cannot find the change, it says so instead of the target lines, such as
`PR #412 : not found.`. When it found the change but could not judge any target, it
prints the verdict of the change with its reason, such as
`NOT DEPLYD - not merged, still open`. When GitHub could not be asked,
the merge line says `matched on the subject, the API being unavailable`.
[All verdicts](all-verdicts.md#reasons) lists every reason. In `--json`, each target
and the change have the same reasons in a `reasons` field.

[< README](../README.md)
