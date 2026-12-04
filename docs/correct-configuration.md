# Correct the configuration

[Auto-configuration](auto-configuration.md) attempts to get as close as possible, but workflows can vary
too much for it to read every repo exactly right. When a report looks wrong, for example
when a target is missing or a workflow lands in the wrong environment, you
can correct it with a `.deplyd.json` in the repo root. You commit that file, so one fix
works for everyone who runs Deplyd in that repo.

## Steps

1. Run `deplyd config` to see what auto-configuration found.
2. Run `deplyd config init` to write the detected configuration to a file you can edit.
3. Correct what is wrong. Every key is optional, so remove the keys you don't need.
   [Common fixes](#common-fixes) shows the usual ones.
4. Move the file to the repo root as `.deplyd.json` and commit it.

Run `deplyd config` again to check the result. [Configuration](configuration.md#keys)
lists every key.

## Common fixes

Each fix below starts from a problem you see in the report, and shows the key that
corrects it.

### A workflow is missed, or wrongly counted as a deploy

Set `deployPattern` to the words your deploy workflows use in their filename or
`name:`.

```json
{
  "deployPattern": "deploy|release|shipit"
}
```

### The environments are wrong

List your environments. Your names replace the detected ones. Give an environment
`workflows` when the wrong workflows end up in it.

```json
{
  "environments": {
    "production": { "workflows": ["shipit.yml"] },
    "staging": {}
  }
}
```

### Jobs that are not targets

`ignoreJobs` removes jobs that are not targets, like a notification step.
`targetJobs` adds jobs that ship something but were not recognised.

```json
{
  "ignoreJobs": ["merge", "notify", "smoke"],
  "targetJobs": ["ship-it"]
}
```

### A target covers the wrong paths

A target's [scope](concepts.md#scope) is the paths it covers, like `services/api`. Set
`scopes` per target label.

```json
{
  "scopes": {
    "API": ["services/api"],
    "WEB": ["services/web"]
  }
}
```

### A target is missing

A target that last deployed a long time ago may fall outside the runs Deplyd reads. By
default Deplyd reads at most 15 runs per deploy workflow. Raise `lookBack`, or try a
higher value first with `--look-back`.

```json
{
  "lookBack": 30
}
```

### Deploys outside of GitHub Actions

Services like Vercel deploy without a workflow, but record each deploy on GitHub as a
deployment. Deplyd reads these deployments as deploys. A repository with no deploy workflows
needs no setup. A target that comes from a deployment shows `deployment` and its ID
instead of a run:

```output
$ deplyd status --environment production

production  ·  3 targets

  STOREFRONT  everything
  ✓ DEPLYD     b5357988f  2026-11-27 15:05  Round cutout corners in the render (#6371)
    deployment 8111717504
```

Each GitHub environment whose newest deployment was made outside GitHub Actions
becomes a target. The part before the dash is the environment
and the part after it is the label, so `Production – storefront` shows up as
`STOREFRONT` under `--environment production`.

If a repository has both deploy workflows and deployments, list the deployment
environments:

```json
{
  "deployments": ["Production – web", "Preview – web"]
}
```

[< README](../README.md)
