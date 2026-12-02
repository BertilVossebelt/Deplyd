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
  merge      7d3d3eb

  API       ✓ DEPLYD       in 7d3d3eb
  WEB       ✗ NOT DEPLYD   deployed 2df76ed
```

The pull request is live on `API`. `WEB` still runs `2df76ed`, which does not
contain the pull request, so the command exits `3`.

## Terms

### Per target

| Output      | Description                                                                   |
|-------------|-------------------------------------------------------------------------------|
| the date    | when that target finished deploying, not when the commit was written          |
| the state   | `DEPLYD`, `VERIFIED` or `UNCERTAIN`, see [State](concepts.md#state)           |
| `because`   | what made it uncertain: the run that failed, or the reading that did not hold |
| `server`    | the commit the version endpoint named, or why it could not be asked           |
| `skipped`   | steps the run skipped, as a warning. It does not change the target's state    |

A skipped step is a warning and not `UNCERTAIN`. Workflows can skip steps on purpose,
and a skip does not have to mean the target was not deployed. Marking each skip
`UNCERTAIN` would mark many successful deploys as uncertain. A skip still leaves a
little doubt, so Deplyd shows it as a warning.

### Per change

The verdict line names the verdict and the commit it is about: `DEPLYD in <sha>`,
`REVERTED undone before <sha>` or `NOT DEPLYD deployed <sha>`. Every verdict is listed
in [Verdicts](verdicts.md#all-verdicts).

When a revert undid only some of the change's files in a target, a warning line below
`DEPLYD` names it: `partly reverted by <sha>  <subject>`. In `--json`, that target has
`status` `deplyd`, `uncertain` `true` and the revert in `reverts`.

[< README](../README.md)
