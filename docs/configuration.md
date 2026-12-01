# Configuration

Deplyd reads two settings files. An option on the command line wins over both.

| File                   | Location                       | Holds                                              | Written by                            |
|------------------------|--------------------------------|----------------------------------------------------|---------------------------------------|
| `.deplyd.json`         | the repo root, committed       | how the repo deploys, shared with everyone who uses it | `deplyd config init`, then edited by hand |
| `deplyd.settings.json` | your config directory          | your own defaults and hooks, for every repo        | `deplyd remember`, `deplyd hooks`     |

The config directory is `%APPDATA%\deplyd` on Windows, and `$XDG_CONFIG_HOME/deplyd`
or `~/.config/deplyd` elsewhere.

## .deplyd.json

`deplyd config` shows the detected configuration. `deplyd config init` writes it to a
file you can edit, to correct what [detection](#detection) got wrong. Every key is optional. Move it to the repo root as `.deplyd.json` and commit
it to share the fixes.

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

| Key                             | Fixes                                                                       |
|---------------------------------|-----------------------------------------------------------------------------|
| `deployPattern`                 | a deploy workflow not being found, or a non-deploy one being treated as one |
| `environments`                  | the wrong environment list. Your names replace the detected ones            |
| `environments.<name>.workflows` | the wrong workflows for an environment. An explicit list always wins        |
| `ignoreJobs`                    | a job showing up as a target that should not                                |
| `targetJobs`                    | a job that should be a target and is not                                    |
| `scopes`                        | which paths a target covers. Keyed by the label reported                    |
| `syncBranches`                  | a sync between branches, like `main` into `staging`, showing up as a change |
| `groupMergedCommits`            | each commit of a merged pull request showing up as its own row              |
| `deployments`                   | deploys made outside Actions, like Vercel's, being left out                 |
| `verify`                        | no proof that the server runs the deployed commit                           |
| `lookBack`                      | a target missing because it last deployed longer ago than the last 15 runs  |

`syncBranches` lists branches whose squash-merged pull requests are syncs, not changes.

`groupMergedCommits: true` shows one row per pull request merged with a merge commit.
The merge subject names the pull request. If it does not, GitHub is asked which pull
request the merge merged.

`verify` names a version endpoint per target, which gets a GET. `field`
is a dotted path to the commit in a JSON response; without it the whole response body is read.
The commit may sit inside other text, like `0.2.829+b23de9a393`, and may be short.
Without `environment` or `target` an entry applies to all of them. The first match wins.

## GitHub Deployments

Services like Vercel deploy without a workflow, but record each deploy on GitHub as
a deployment. Deplyd reads these as deploys, so everything works the same as for
Actions. A repository with no deploy workflows needs no setup.

```
$ deplyd status -E production

production  -  3 targets

  STOREFRONT  everything
  + DEPLYD     b5357988f  2026-11-27 15:05  Round cutout corners in the render (#6371)
    deployment 8111717504
```

Each GitHub environment becomes a target. The part before the dash is the
environment and the part after it is the label, so `Production – storefront`
shows up as `STOREFRONT` under `-E production`.

If a repository has both deploy workflows and deployments, list the deployment
environments in `.deplyd.json`:

```json
{
  "deployments": ["Production – web", "Preview – web"]
}
```

## Detection

GitHub Actions is very flexible, so detection will never be perfect. It aims to work
without setup for common patterns, and to come as close as possible for the rest.
The goal is that you need as few manual corrections as possible.

Deplyd reads the workflow files in `.github/workflows`. `deplyd config` shows what it
found. When a rule gets it wrong, the key under each rule corrects it.

### Deploy workflows

A workflow is a deploy workflow when one of these holds:

- its filename or `name:` contains `deploy`, `release`, `publish`, `ship` or `cd`
- a job declares an `environment:`
- a step uses a known deploy action, like `azure/webapps-deploy` or `actions/deploy-pages`
- a step runs a known deploy command, like `kubectl apply`, `terraform apply` or `npm publish`

Corrected by `deployPattern`.

### Environments

An environment name comes from:

- the workflow's filename, like `deploy-production.yml`
- a job's `environment:`
- a `workflow_dispatch` choice input named `environment`, `env`, `target` or `stage`

Environments are optional: a repo with only a `deploy.yml` works too. Corrected by
`environments`.

### Targets

A target is a job in a deploy workflow that ships something. It declares an
`environment:`, runs a known deploy action or command, or calls another workflow.
The job's name becomes the label, so `deploy-api` reports as `API`.

Corrected by `ignoreJobs` and `targetJobs`.

### Scope

A target's scope is the paths it covers. It comes from the first of these that is set:

1. the job's `defaults.run.working-directory`
2. the `working-directory` that all of the job's steps use
3. for a job that calls another workflow, the working directories or `paths:` filter
   of that workflow
4. the workflow's `paths:` trigger filter, when the workflow has only one job

Without a scope, a target covers everything. Corrected by `scopes`.

[< README](../README.md)
