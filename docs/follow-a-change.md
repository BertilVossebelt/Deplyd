# Follow a change to production

Many repos deploy to staging first and to production later. This tutorial follows one
pull request through both [environments](concepts.md#environment), and shows how
Deplyd answers the question "is my change live?" for each of them.

The example repo has two deploy workflows. `deploy-staging.yml` deploys every push to
`main` to staging. `deploy-production.yml` deploys to production when someone starts
it by hand. Pull request #1 is live on both environments. Pull request #2 is merged
and deployed to staging, but not yet to production.

## 1. Ask what is deployed

Run `deplyd status`:

```output
$ deplyd status

production  ·  1 target

  WEB  everything
  ✓ DEPLYD     df6d152  2026-09-24 12:00  feat: add the home page (#1)
    run        500
    pending    PR #2  feat: greet the whole world

deplyd changes  ·  Ada Lovelace  1-1 of 1

  2026-09-24 11:52  PR #1  feat: add the home page
```

The repo has two environments. When one of them is production, Deplyd shows production
unless you choose another one. The `WEB` target runs commit `df6d152`, which is pull
request #1. The `pending` line lists merged changes that production does not run yet,
so pull request #2 is waiting there.

## 2. List the environments

Run `deplyd list environments` to see which environments Deplyd found:

```output
$ deplyd list environments

Environments
  production  1 workflow(s)
                deploy-production.yml
  staging     1 workflow(s)
                deploy-staging.yml

Use any of these, or a prefix: deplyd -E <name>
```

Each environment shows the workflows that deploy to it. `--environment` takes any of
these names, or the start of one, like `--environment stag`.

## 3. Check the change on staging

Ask about pull request #2 on staging:

```output
$ deplyd status pr 2 --environment staging

staging  ·  1 target

  WEB  everything
  ✓ DEPLYD     f080d7f  2026-09-24 12:00  feat: greet the whole world (#2)
    run        600

PR #2  greet the whole world
  merge      f080d7f

  WEB       ✓ DEPLYD       in f080d7f
```

The last line is the [verdict](verdicts.md) for the `WEB` target. `DEPLYD in f080d7f`
says the change is in the commit that staging runs. The command exits `1`, the code
for `DEPLYD`.

## 4. Check the change on production

Ask the same question without `--environment`, so for production:

```output
$ deplyd status pr 2

production  ·  1 target

  WEB  everything
  ✓ DEPLYD     df6d152  2026-09-24 12:00  feat: add the home page (#1)
    run        500

PR #2  greet the whole world
  merge      f080d7f

  WEB       ✗ NOT DEPLYD   deployed df6d152
```

The verdict is now `NOT DEPLYD`. Production runs commit `df6d152`, and the change is
not in it. The command exits `3`, so a script can tell this answer apart from
`DEPLYD`.

## 5. Check again after the production deploy

Someone starts `deploy-production.yml`, and the run deploys commit `f080d7f`. Ask
again:

```output
$ deplyd status pr 2

production  ·  1 target

  WEB  everything
  ✓ DEPLYD     f080d7f  2026-09-24 12:00  feat: greet the whole world (#2)
    run        501

PR #2  greet the whole world
  merge      f080d7f

  WEB       ✓ DEPLYD       in f080d7f
```

Production now runs `f080d7f` from run `501`, and the verdict is `DEPLYD`.

Instead of asking again, you can run `deplyd watch pr 2 --environment production`
before the deploy. The watch polls GitHub and stops when the change is live.

## Next

- [Verdicts](verdicts.md) explains every verdict and its exit code.
- [Wait for a deploy in CI](ci.md) holds a CI job until a change is live.
- [Watch deploys](watching.md) keeps a watch running in the background.

[< README](../README.md)
