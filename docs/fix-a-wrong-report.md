# Fix a wrong report

Deplyd configures itself from your workflows. This is called
[auto-configuration](auto-configuration.md). Workflows vary a lot, so in some repos
auto-configuration gets a target wrong. This tutorial walks you through the fix for one
common case once: a job that only checks something, reported as a target.

The example repo has one workflow, `deploy.yml`, with two jobs. `build-image` builds a
Docker image to check that it builds, but does not push it. `deploy-web` deploys the
site to production.

```yaml
jobs:
  build-image:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: docker/build-push-action@v6
        with:
          context: .
          push: false
  deploy-web:
    needs: build-image
    runs-on: ubuntu-latest
    environment: production
    steps:
      - uses: actions/checkout@v4
      - run: echo "Deploying the web app"
```

## 1. Spot the wrong target

Run `deplyd status`:

```output
$ deplyd status

production  ·  2 targets

  BUILD-IMAGE  everything
  ✓ DEPLYD     c237db2  2026-09-24 12:00  feat: add the home page (#1)
    run        500

  WEB  everything
  ✓ DEPLYD     c237db2  2026-09-24 12:01  feat: add the home page (#1)
    run        500

deplyd changes  ·  Ada Lovelace  1-1 of 1

  2026-09-24 11:52  PR #1  feat: add the home page
```

The repo deploys one thing, but the report shows two [targets](concepts.md#target).
`WEB` is the `deploy-web` job. `BUILD-IMAGE` is the `build-image` job.
Auto-configuration counts `build-image` as a target because it uses
`docker/build-push-action`, which usually pushes an image. Here `push: false` means the job ships nothing.

## 2. Write the configuration to a file

Run `deplyd config init`. It writes what auto-configuration found to a file you can edit, and
prints where it put the file. The file is outside of your repo, and Deplyd reads it from
now on. Its `ignoreJobs` list holds the job names auto-configuration already skips:

```json
{
  "ignoreJobs": [
    "merge",
    "environment",
    "notify",
    "trigger",
    "lint",
    "test",
    "summary",
    "setup",
    "prepare",
    "complete",
    "build-image"
  ]
}
```

## 3. Ignore the job

Add `"build-image"` to the end of `ignoreJobs`, as above. Your list replaces the
default list, so keep the names that are already there. An empty list ignores
nothing, and leaving the key out keeps the defaults. Every key is optional, so
remove the other keys that `config init` wrote. The file then looks like the example
above.

Copy the file into the repo root as `.deplyd.json`. `config init` prints the exact
copy command.

## 4. Check the report

Run `deplyd status` again:

```output
$ deplyd status

production  ·  1 target

  WEB  everything
  ✓ DEPLYD     c237db2  2026-09-24 12:01  feat: add the home page (#1)
    run        500

deplyd changes  ·  Ada Lovelace  1-1 of 1

  2026-09-24 11:52  PR #1  feat: add the home page
```

`BUILD-IMAGE` is gone, and `WEB` is the only target. Commit `.deplyd.json`, so the fix
works for everyone who runs Deplyd in this repo.

## Next

- [Correct the configuration](correct-configuration.md) shows the fix for other mistakes, like
  a wrong environment or a missing target.
- [Auto-configuration](auto-configuration.md) explains the rules it follows.

[< README](../README.md)
