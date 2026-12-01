# Output

Deplyd reports what happened as honestly as it can. It does not guess: when there is
reasonable evidence that something does not line up, a target is `UNCERTAIN`, not
`DEPLYD`. A change that did not
ship is never reported as live.

## Reading a report

`deplyd status` prints one block per target, then your changes that are live:

```
production  -  2 targets

  API  services/api
  + DEPLYD     7d3d3eb  2026-09-25 13:05  Merge pull request #412 from Deplyd/feature-412
    run        500

  WEB  services/web
  + DEPLYD     2df76ed  2026-09-24 12:02  Merge pull request #410 from Deplyd/feature-410
    run        510
    skipped    Deploy web bundle
    pending    PR #414  feat(web): show the deployed sha in the footer
               PR #412  feat(api,web): paginate the invoice export

deplyd changes  -  Bertil  1-4 of 4

  API       2026-09-25 10:20  PR #412  feat(api,web): paginate the invoice export
  API       2026-09-24 13:10  PR #411  feat(api): add invoice export endpoint
  API       2026-09-24 09:30  PR #410  feat(api): collapse duplicate deploy records
  API       2026-09-09 10:05  PR #401  feat(api): rotate the signing key on a schedule
```

| Line                              | Description                                                                 |
|-----------------------------------|-----------------------------------------------------------------------------|
| `production  -  2 targets`        | the environment, and how many targets it has                                |
| `API  services/api`               | the target's label and the paths it covers, or `everything` without a scope |
| `+ DEPLYD  7d3d3eb  2026-09-25 …` | the target's state, the commit it runs, when that deploy finished, and the commit's subject |
| `run 500`                         | the deploy run that shipped it, or `deployment` for a GitHub Deployment     |
| `skipped`                         | steps that run skipped                                                      |
| `pending`                         | merged changes that are not in the deployed commit yet                      |
| `deplyd changes  -  Bertil  1-4 of 4` | the author, and which page of their live changes is shown. A `+` after the total means at least that many |
| `API  2026-09-25 10:20  PR #412 …` | the target a change went out with, when it was made, and the pull request  |

A target is one thing a deploy ships, usually one job in a deploy workflow. Here
`deploy-api` became `API`. `+` is good, `!` is a warning and `x` is bad. Most
terminals show `✓` and `✗` instead.

`deplyd status pr 412` prints the same target blocks, then the verdict per target:

```
PR #412  paginate the invoice export
  merge      7d3d3eb

  API       + DEPLYD       in 7d3d3eb
  WEB       x NOT DEPLYD   deployed 2df76ed
```

The pull request is live on `API`. `WEB` still runs `2df76ed`, which does not
contain it, so the command exits `3`.

## Terms

### Per target

| Output      | Description                                                                   |
|-------------|-------------------------------------------------------------------------------|
| the date    | when that target finished deploying, not when the commit was written          |
| `DEPLYD`    | built and released, with no newer deploy failing or in flight                 |
| `VERIFIED`  | `DEPLYD`, and the server's version endpoint runs the same commit              |
| `UNCERTAIN` | a newer deploy did not complete, the commit could not be read reliably, or the server runs another commit |
| `because`   | what made it uncertain: the run that failed, or the reading that did not hold |
| `server`    | the commit the version endpoint named, or why it could not be asked           |
| `skipped`   | steps the run skipped, as a warning. It does not change the target's state    |

A skipped step is a warning and not `UNCERTAIN`. Workflows often skip steps on purpose,
and a skip usually does not mean the target was not deployed. Marking it `UNCERTAIN`
would mark many healthy deploys as uncertain. A skip technically still leaves a little doubt, so
the warning shows it, to stay transparent.

### Per change

| Output                         | Description                                                                 |
|--------------------------------|-----------------------------------------------------------------------------|
| `DEPLYD in <sha>`              | it is in the deployed commit                                                |
| `VERIFIED in <sha>`            | it is in the deployed commit, and the server runs that commit               |
| `DEPLYD in <sha> as a copy`    | the commit is absent but the same change is there, cherry-picked or rebased |
| `REVERTED undone before <sha>` | it shipped, then was undone before the deployed commit                      |
| `NOT DEPLYD deployed <sha>`    | neither the commit nor an equivalent change is there                        |
| `NOT MERGED`                   | still open, or closed without merging                                       |
| `NOT COVERED`                  | it changed no path any target covers                                        |

Nothing outside the server can prove the process actually restarted. If the server
exposes the commit it runs, set `verify` and a match becomes `VERIFIED`.

`DEPLYD` means the commit shipped. A later commit rewriting the same lines is listed
underneath rather than judged.

[< README](../README.md)
