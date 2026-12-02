# Wait for a deploy in CI

A step in CI often depends on a deploy. For example, the end-to-end tests should only
run against staging once the pull request is live there. Deplyd can make a CI job wait
for that, and fail the job when the change does not arrive.

## Wait for the change

`status pr` answers right now. A CI job usually runs straight after the merge, before
the deploy has finished, so it needs to wait. `watch pr` and `watch commit` poll until the
change is live and then exit with the same codes as `status pr`:

```bash
deplyd watch pr 412 --environment staging --for 30m
```

`--for` sets how long to wait. When the time is up, Deplyd exits with the verdict of
that moment, so `3` means the change still was not deployed after 30 minutes.

## Set up the job

Deplyd reads the history from your local clone and the runs from the GitHub API. A CI
job needs both:

- **History**: clone with full history. A shallow clone lacks the commits Deplyd
  compares, and ends in `commit-missing-locally`.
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

  - run: deplyd watch pr ${{ github.event.pull_request.number }} --environment staging --for 30m || [ $? -eq 1 ]
    env:
      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
```

## Read the result

`watch pr` exits with the same code as `status pr`. Both `0` and `1` mean the change
is deployed. A step fails on any exit code other than `0`, so the example adds
`|| [ $? -eq 1 ]` to accept `1` too. Every other code fails the job.

[Exit codes](scripting.md#exit-codes) lists every code, and when to accept only `0`.

[< README](../README.md)
