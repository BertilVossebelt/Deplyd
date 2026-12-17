# Auto-configuration

Deplyd configures itself from your workflows. This is called auto-configuration. It decides which workflows deploy, to which environments, which jobs
are targets, and which paths each target covers. This page explains the rules, so you
can tell why Deplyd sees your repo the way it does.

A workflow can be written in countless ways, so a set of rules can't always read
every repo exactly right. Auto-configuration attempts to get as close as possible, so you have as little as
possible to correct. Whatever it still gets wrong, you fix in `.deplyd.json`.

So when auto-configuration has to choose between two mistakes, it picks the one that takes
fewer corrections to fix. Hiding 1 workflow that should show takes one correction to
bring back. Showing 5 workflows that should be hidden takes five. Auto-configuration hides the
one.

Deplyd reads the workflow files in `.github/workflows`. `deplyd config` shows what it
found, including workflows the YAML reader refuses (see [Workflow YAML](workflow-yaml.md)).
When a rule gets it wrong, the key named under it corrects it, as
[Correct the configuration](correct-configuration.md) shows.

## Deploy workflows

Deplyd finds the deploy workflows by their names first. A workflow is a deploy
workflow when its filename or `name:` has a word that starts with `deploy`,
`release`, `publish` or `ship`, or the word `cd`.

Only when no workflow matches by name, Deplyd tries the next rule, and then the last:

1. A job declares an `environment:`.
2. A step uses a known deploy action, like `azure/webapps-deploy` or
   `actions/deploy-pages`, or runs a known deploy command, like `kubectl apply`,
   `terraform apply` or `npm publish`.

Corrected by [`deployPattern`](configuration.md#keys).

## Environments

An environment name comes from:

- the workflow's filename, like `deploy-production.yml`
- a job's `environment:`
- a `workflow_dispatch` choice input named `environment`, `env`, `target` or `stage`
- a GitHub Deployment environment, for deploys made outside GitHub Actions

Environments are optional: a repo with only a `deploy.yml` works too. Corrected by
[`environments`](configuration.md#keys).

## Targets

A job in a deploy workflow is a [target](concepts.md#target) when it ships something.
That is when it declares an `environment:`, has the word `deploy` or `deployment` in
its name, runs a known deploy action or command, uses an action with `deploy` or
`deployment` in its name, or calls another workflow. The owner part of an action, like
`deploy-tools` in `deploy-tools/lint`, does not count. When no job in a deploy workflow
ships something, every job that is not ignored is a target.

A job is never a target when it deploys to another environment than the one you
chose, or when it ran with fewer than three steps. An `environment:` with an
expression, like `${{ inputs.environment }}`, names no environment until the run
starts, so Deplyd does not compare it. GitHub counts its own setup and
cleanup steps too, so in practice that only drops a job without a step of its own. A skipped job does not count as too short.
The job's name becomes the label, so `deploy-api` reports as `API`.

A job in a called workflow reaches GitHub with the names of its callers in front, like
`Deploy / Deploy API / deploy-api`. Deplyd follows each `uses:` to the workflow it
calls, as deep as the calls go, and reads the job that does the work.

Deplyd does not look inside composite actions, like `uses: ./.github/actions/deploy`.
A deploy in one is found only through the job and its steps: the job's
`environment:` or name, the action's name, or the job's other steps. A checkout in one
is assumed to use the commit the run started from.

Corrected by [`ignoreJobs` and `targetJobs`](configuration.md#keys).

## Scope

A target's scope is the paths it covers. It comes from the first of these that is set:

1. the job's `defaults.run.working-directory`
2. the `working-directory` that all of the job's steps use, of the steps that set one
3. for a job that calls another workflow, the working directories or `paths:` filter
   of that workflow
4. the workflow's `paths:` trigger filter, when the workflow has only one job

A working directory that starts with an expression, like
`${{ inputs.environment }}/src/api`, works in a folder the run names itself. Deplyd
drops the expression and uses the rest, `src/api`, when the repo has that path.

Without a scope, a target covers everything. Corrected by [`scopes`](configuration.md#keys).

[< README](../README.md)
