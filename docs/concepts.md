# Glossary

The docs use a few terms with a fixed meaning. This page explains each one.

## Environment

An environment is where a deploy goes, like `production` or `staging`. Deplyd takes
the names from your workflows, and from GitHub Deployments made outside Actions. It looks at filenames like `deploy-production.yml`, a
job's `environment:`, and a choice input named `environment`, `env`, `target` or `stage`. A repo without environments
works too. `--environment` picks one, and `deplyd list environments` lists them.

## Target

A target is one part of your app that deploys on its own, like an API or a website.
It is usually one job in a deploy workflow, and the job name becomes its label: the
job `deploy-api` shows up as `API`. An environment can have several targets.

Deplyd reports per target, because one pull request can reach the API and not yet the
website. Each target has a [scope](#scope).

[Auto-configuration](auto-configuration.md) explains how targets are found.

## Scope

A scope is the paths a target covers, like `services/api`. Deplyd only counts a change
for a target when the change touches a file inside its scope, or when the change's
files cannot be read. A target without a scope
covers everything.

[Auto-configuration](auto-configuration.md#scope) explains how a scope is found.

## Deploy run

A deploy run is one run of a deploy workflow on GitHub Actions. A deploy recorded as a
GitHub Deployment, like Vercel's, counts as one too. Deplyd reads deploy runs to find
out what is deployed. It never asks your servers, unless you set
[`verify`](verify.md).

## Deployed commit

The deployed commit is the commit a target runs. It comes from the successful deploy run of
that target that finished last, or from an older run when that one cannot be read. Everything that commit contains is live on the target.

## Change

A change is a pull request, or a commit pushed without one. A change can reach a
target in several ways. It can be merged, squashed, cherry-picked or rebased. Deplyd
looks for it in each of these forms.

A change that is merged but not in the deployed commit yet is **pending**.

## State

The state of a target says how sure Deplyd is about its deployed commit:

| State       | Meaning                                                             |
|-------------|---------------------------------------------------------------------|
| `DEPLYD`    | the deploy run succeeded, and nothing casts doubt on it             |
| `VERIFIED`  | `DEPLYD`, and the server confirms it runs the deployed commit       |
| `UNCERTAIN` | something casts doubt, like a newer deploy run that failed          |

[Verdicts](verdicts.md#target-state) lists what makes a target `UNCERTAIN`.

## Verdict

A verdict is the answer to "is this change deployed?", per target and for the change
as a whole. `status pr` and `status commit` give one, and exit with a code that matches
it. [All verdicts](all-verdicts.md) lists every verdict, and [Verdicts](verdicts.md#the-verdict) explains how Deplyd reaches it.

## Watcher

`deplyd watch` keeps running and reports deploys and changes as they happen. A watch
that runs in the background is a watcher. See [Watching](watching.md).

## Hook

A hook is your own script that a watch runs on each event, like a deploy that
succeeded. See [Hooks](hooks.md).

[< README](../README.md)
