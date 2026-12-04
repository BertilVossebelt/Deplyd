# Find what a deploy shipped

When something breaks right after a deploy, the first question is what that deploy
changed. Deplyd answers it per [target](concepts.md#target): the pull requests and
commits that a deploy run brought since the deploy before it.

## Find the run

`deplyd list runs` lists the recent deploy runs, newest first:

```output
$ deplyd list runs

Recent production deploy runs, newest first

  501  2026-09-25 12:00  ✓  Deploy production #42  a7f0c3b  feat: add an about page (#3)
  500  2026-09-24 12:00  ✓  Deploy production #41  8754bb2  feat: add the home page (#1)

deplyd status run <id> shows what a run brought.
```

Each line shows the run ID, the start time, the result, the workflow name and run number,
the commit the run started from and its title. The run ID is the number `status run` takes. Add
`--environment` to list the runs of another environment.

## See what the run brought

Run `deplyd status run` with the run ID:

```output
$ deplyd status run 501

production run 501  ·  1 target

  WEB  everything
  ✓ DEPLYD     a7f0c3b  2026-09-25 12:00  feat: add an about page (#3)
    before     8754bb2  2026-09-24 12:00  feat: add the home page (#1)
    brought    PR #3  Ada Lovelace  feat: add an about page
               PR #2  Ada Lovelace  feat: greet the whole world
```

- `DEPLYD` is the commit this run deployed.
- `before` is the commit the deploy before it deployed to the same target.
- `brought` lists every pull request and commit between those two commits that
  touches the target's scope, with its author.

`status run` also takes the run's URL from GitHub, or the ID of a deployment for
deploys outside of GitHub Actions.

## When the deploy before is unknown

Deplyd reads 15 runs per deploy workflow by default. For the oldest run it read, the
deploy before it is outside of those runs:

```output
$ deplyd status run 500

production run 500  ·  1 target

  WEB  everything
  ✓ DEPLYD     8754bb2  2026-09-24 12:00  feat: add the home page (#1)
    before     not among the recent runs, so what it brought is unknown
```

Raise `--look-back` to read more runs, for example `--look-back 30`.

[< README](../README.md)
