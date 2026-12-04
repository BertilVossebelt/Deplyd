# Troubleshoot

Use this page when Deplyd stops with a message instead of a report. Each section starts
with the message. When Deplyd shows a report that is wrong, see
[Fix a wrong report](fix-a-wrong-report.md) instead.

## No deploy runs found

```
Inspecting production deploys...
  no runs read for deploy.yml

No production deploy runs found.

  The workflows deplyd found have never run, or the runs are older than it looks back.
  Run deplyd config to see which workflows it is looking at.
```

Deplyd found a deploy workflow in `.github/workflows`, but read no runs of it from
GitHub. This has several causes, and Deplyd shows the same message for each of them.

| Cause                                 | Check                                                     |
|---------------------------------------|-----------------------------------------------------------|
| The workflow has never run            | the Actions tab of the repo on GitHub                     |
| The runs are older than Deplyd reads  | `--look-back`, see [Configuration](configuration.md)      |
| Deplyd reads the wrong workflow       | `deplyd config`, see [Correct the configuration](correct-configuration.md) |
| The token is not valid                | `deplyd quota`                                            |
| The token has no access to the repo   | `gh repo view`                                            |
| `origin` is not a repo on github.com  | `git remote get-url origin`, or see [The remote](configuration.md#the-remote) |

`deplyd quota` stops with `GitHub said nothing about the allowance` when GitHub does not
accept the token. Deplyd takes the token from `GITHUB_TOKEN`, or else from `gh auth token`.

`gh repo view` shows the repo when your sign-in can read it. A token can be valid and
still have no access to one repo. See [Access](install.md#access) for the access
Deplyd needs.

## Not a git repository

```
Not a git repository: C:\Users\you\Downloads

  Either cd into a repo first, or point at one:
  deplyd --repo-path <path to a repo>
  deplyd remember repo <path to a repo>
```

Deplyd reads the repo in the current directory. Go to a clone of the repo, or give
the path with `--repo-path`. `deplyd remember repo` keeps the path as your default.

## No .github/workflows found

```
No .github/workflows found in C:/Users/you/Development/app

  There is nothing for deplyd to inspect in this repository.
```

Deplyd reads the deploy workflows from your local clone. Without workflows, Deplyd
reads GitHub Deployments instead. This message means Deplyd found neither.

Pull the latest commits when the workflows were added after you cloned. When the repo
deploys through GitHub Deployments, check the token as in
[No deploy runs found](#no-deploy-runs-found). A token without access reads no
deployments either.

## No origin remote

```
This repository has no origin remote, so there is nothing on GitHub to read.

  deplyd reads runs and deployments for the repo origin points at.
```

Deplyd finds the repo on GitHub through the `origin` remote. Add it with
`git remote add origin <url>`. When you set another remote in `deplyd.remote`, the
message names that remote, and that remote must exist. See
[The remote](configuration.md#the-remote).

## The GitHub CLI is missing or not signed in

```
the GitHub CLI (gh) is required and was not found
```

```
gh is installed but not signed in: <message from gh>
```

Deplyd uses the token of the GitHub CLI when `GITHUB_TOKEN` is not set. Install the
GitHub CLI, then sign in with `gh auth login`. A terminal that was open before the
install does not see the new `gh` on its PATH, so run `gh auth login` in a new
terminal. Deplyd itself also looks for `gh` where it is usually installed.

A watcher started at boot cannot always reach the token of the GitHub CLI. See
[Watching](watching.md#at-boot).

## Rate limit

GitHub allows a token a fixed number of API requests per hour. When the rate limit is
used up, GitHub refuses requests until the hour resets. `deplyd quota` shows the
remaining requests and when they refill.

A watch uses requests on every poll. Poll less often with `--every`, for example
`--every 5m`. [API usage](api-usage.md) shows the requests per command.

## Commit missing locally

A pull request whose merge commit is not in your local clone is `UNKNOWN`, with the
reason `the merge commit a1b2c3d is not in this clone: fetch, then run again`.
`status commit` with a commit that is not in your clone is `UNKNOWN` too. The report
says `No such commit in this clone. Fetch, then run this again.` Run
`git fetch`, then try again. In CI, clone with full history, see
[Wait for a deploy in CI](ci.md#set-up-the-job).

## Pull request not found

A pull request that does not exist, or that your token has no access to, is `UNKNOWN`.
The report says `PR #412 : not found.` and `No such pull request, or no access to it.` When the subject of a commit on the
default branch ends with the number, like `(#412)`, Deplyd judges that
commit instead, with the reason `found by its subject, as GitHub could not be asked`. Check the number, then
check access as in [No deploy runs found](#no-deploy-runs-found).

[< README](../README.md)
