# Wait for a deploy in CI

A step in CI often depends on a deploy. For example, the end-to-end tests should only
run against staging once the pull request is live there. Deplyd can make a CI job wait
for that, and fail the job when the change does not arrive.

## Wait for the change

`status pr` answers right now. A CI job usually runs straight after the merge, before
the deploy has finished, so it needs to wait. `watch pr` and `watch commit` poll until the
change is live and then exit with the same codes as `status pr`. A pull request that
was closed without merging ends the wait at once, with `3`:

```bash
deplyd watch pr 412 --environment staging --for 30m
```

`--for` sets how long to wait. When the time is up, Deplyd looks once more and exits
with that verdict, so `3` means the change still was not deployed after 30 minutes.
When the time runs out while GitHub's rate limit pauses the watch, Deplyd exits with
`8`, `UNCERTAIN`, because its last verdict may be out of date.

## Set up the job

Deplyd reads the history from your local clone and the runs from the GitHub API. A CI
job needs both:

- **History**: clone with full history. A shallow clone lacks the commits Deplyd
  compares, and the verdict ends up `UNKNOWN`.
- **Token**: set `GITHUB_TOKEN`. The token needs read access to contents, actions,
  deployments and pull requests. Deplyd never writes, so read access is enough. See
  [Access](install.md#access) for what each permission is used for.

This GitHub Actions job waits for a pull request to be live on staging before the tests
run:

```yaml
permissions:
  contents: read
  actions: read
  deployments: read
  pull-requests: read

steps:
  - uses: actions/checkout@v5
    with:
      fetch-depth: 0

  - run: |
      curl -fsSL https://raw.githubusercontent.com/BertilVossebelt/Deplyd/main/install.sh | DEPLYD_YES=1 sh
      echo "$HOME/.local/bin" >> "$GITHUB_PATH"

  - run: |
      code=0
      deplyd watch pr ${{ github.event.pull_request.number }} --environment staging --for 30m || code=$?
      case $code in
        0|1) ;;          # VERIFIED or DEPLYD: go on
        *) exit $code ;; # any other verdict stops the job
      esac
    env:
      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
```

## Read the result

`watch pr` exits with the same code as `status pr`, so the code tells you the verdict.
A step fails on any exit code other than `0`, so the example keeps the code and decides
itself which verdicts let the job go on. Which ones you accept is your choice. For
example, add `7` to the `0|1` line to go on when the change is `LIKELY`.

[Exit codes](scripting.md#exit-codes) lists the code of every verdict.

[< README](../README.md)
