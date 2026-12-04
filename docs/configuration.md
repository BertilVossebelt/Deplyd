# Configuration

Every setting Deplyd reads, in one place. To fix a wrong report step by step, see
[Correct the configuration](correct-configuration.md). To set up `verify`, see
[Verify against your server](verify.md).

## Settings files

Deplyd reads two settings files and one git config key. An option on the command
line wins over all of them.

| File                   | Location                  | Holds                                  |
|------------------------|---------------------------|----------------------------------------|
| `.deplyd.json`         | the repo root, committed  | how the repo deploys, shared with everyone who uses it |
| `deplyd.settings.json` | your config directory     | your own defaults and hooks, for every repo |

When the repo has no `.deplyd.json`, Deplyd reads the same keys from a private file
in your config directory instead: `overrides/<repo>-<hash>.json`, where the hash comes
from the path of your clone. `deplyd config init` writes that file, so you can try a
correction before you share it.

The config directory is `%APPDATA%\deplyd` on Windows, and `$XDG_CONFIG_HOME/deplyd`
or `~/.config/deplyd` elsewhere. [`deplyd remember`](commands.md#remember) and
[`deplyd hooks`](hooks.md) write `deplyd.settings.json`, so there is no need to edit
it by hand.

## The remote

Deplyd finds the repo on GitHub through the `origin` remote, and fetches from it. In a
fork, `origin` is usually your fork, while the deploys run in the original repo. To
read the original repo, add it as a remote and set `deplyd.remote` in the git config
of your clone:

```
git remote add upstream https://github.com/BertilVossebelt/Deplyd.git
git config deplyd.remote upstream
```

The key lives in your clone, not in `.deplyd.json`, because each person can name
their remotes differently. `git config --unset deplyd.remote` goes back to `origin`.

## .deplyd.json

`.deplyd.json` sits in the repo root and is committed, so it applies to everyone who
runs Deplyd in that repo. `deplyd config init` writes a starting point to the
private file, or to `.deplyd.json` when the repo already has one.

### Keys

Each key corrects one kind of problem. [Auto-configuration](auto-configuration.md) explains the rules the
first six keys correct.

| Key                             | Fixes                                                                       |
|---------------------------------|-----------------------------------------------------------------------------|
| `deployPattern`                 | a deploy workflow not being found, or a non-deploy one being treated as one |
| `environments`                  | the wrong environment list. Your names replace the detected ones            |
| `environments.<name>.workflows` | the wrong workflows for an environment. Listed workflows replace the detected ones |
| `ignoreJobs`                    | a job showing up as a target that should not. Your list replaces the defaults, and `[]` ignores nothing |
| `targetJobs`                    | a job that should be a target, but counts as shipping nothing               |
| `scopes`                        | which paths a target covers. Each key is a target label from the report     |
| `syncBranches`                  | a sync between branches, like `main` into `staging`, showing up as a change |
| `groupMergedCommits`            | each commit of a merged pull request showing up as its own row              |
| `deployments`                   | deploys made outside of GitHub Actions, like Vercel's, being left out       |
| `verify`                        | no proof that the server runs the deployed commit                           |
| `lookBack`                      | a target missing because it last deployed longer ago than the last 15 runs per deploy workflow |

<details markdown>
<summary>A file with every key</summary>

```json
{
  "deployPattern": "deploy|release|shipit",
  "environments": {
    "production": { "workflows": ["shipit.yml"] },
    "staging": {}
  },
  "ignoreJobs": ["merge", "notify", "smoke"],
  "targetJobs": ["ship-it"],
  "scopes": {
    "API": ["services/api"],
    "WEB": ["services/web"]
  },
  "syncBranches": ["main", "staging"],
  "groupMergedCommits": true,
  "verify": [
    {
      "environment": "production",
      "target": "API",
      "url": "https://api.example.com/version",
      "field": "build.commit"
    },
    {
      "environment": "production",
      "target": "WEB",
      "url": "https://www.example.com/version.txt"
    }
  ],
  "deployments": ["Production – web", "Preview – web"],
  "lookBack": 15
}
```

</details>

### syncBranches

Some teams bring `main` into `staging` through a pull request. When that pull request
is squash-merged, it carries other people's changes under one author, and repeats rows
that are already listed.

`syncBranches` lists the branches such pull requests come from. Deplyd then leaves
those pull requests out of the changes.

```json
{
  "syncBranches": ["main", "staging"]
}
```

### groupMergedCommits

A pull request merged with a merge commit brings all its commits along. Without this
setting, each of those commits shows up as its own row.

`groupMergedCommits: true` shows one row per pull request instead. Deplyd takes the pull
request from the merge subject. If the subject names none, Deplyd asks GitHub which pull
request the merge merged. [API usage](api-usage.md#merges-without-a-pull-request) explains what that
costs.

### verify

`verify` is a list of version endpoints, one entry per target or group of targets.
Deplyd sends a GET to each endpoint, without your GitHub token.

| Field         | Description                                                            |
|---------------|------------------------------------------------------------------------|
| `url`         | the version endpoint                                                   |
| `field`       | a dotted path to the commit in a JSON response; without it the whole response body is read |
| `environment` | the environment the entry applies to; without it, all of them          |
| `target`      | the target the entry applies to; without it, all of them               |

The commit may sit inside other text, like `0.2.829+b23de9a393`, and may be short.
The first entry that matches a target wins.

### deployments

`deployments` lists the GitHub environments whose deployments Deplyd reads, for deploys
made outside of GitHub Actions. You only need it when a repo has both deploy workflows
and deployments. See
[Deploys outside of GitHub Actions](correct-configuration.md#deploys-outside-of-github-actions).

[< README](../README.md)
