# Hook events

Each run of a [hook](concepts.md#hook) gets one event: a single JSON object on stdin.
This page lists what an event holds. To register a hook, see
[Set up hooks](hooks.md).

## Kinds

`kind` says what happened:

| Kind               | When                                     |
|--------------------|------------------------------------------|
| `deploy.started`   | a deploy run for a target started        |
| `deploy.succeeded` | that deploy run succeeded                |
| `deploy.failed`    | that deploy run ended without success, for example failed, cancelled or timed out |
| `change.live`      | a change is now live                     |

## Example

This is the event `deplyd hooks test` sends, shortened to two changes:

```json
{
  "kind": "deploy.succeeded",
  "environment": "production",
  "label": "API",
  "id": "10234567890",
  "title": "deploy succeeded",
  "url": "https://github.com/acme/widgets/actions/runs/10234567890",
  "actor": "ada",
  "finishedAt": "2026-11-28T14:03:00Z",
  "targets": [
    {
      "label": "API",
      "commit": "4f2a9c1e0b7d",
      "state": "deplyd",
      "previousCommit": "77c0d2a91f3e",
      "previousRunId": 10234500000,
      "changes": [
        {
          "label": "API",
          "author": "Ada Lovelace",
          "id": "PR #412",
          "title": "feat(billing): add invoice export endpoint (#412) ACME-101",
          "commit": "4f2a9c1",
          "url": "https://github.com/acme/widgets/pull/412",
          "reverted": false
        },
        {
          "label": "API",
          "author": "Grace Hopper",
          "id": "PR #415",
          "title": "fix(billing): round totals per line (#415)",
          "commit": "8d01e7b",
          "url": "https://github.com/acme/widgets/pull/415",
          "reverted": true
        }
      ]
    }
  ]
}
```

## Fields

Every event has `kind`, `label`, `id`, `title` and `url`. The other fields depend on
the kind:

| Field         | Description                                                                 |
|---------------|-----------------------------------------------------------------------------|
| `environment` | the environment the watch looks at, absent when the repo has none           |
| `label`       | the target the event is about. For a run that deployed no known target yet, such as a queued or failed one, the workflow file, like `deploy.yml`. A run that deployed several targets gives one event, with the first target's label |
| `id`          | the run id for a deploy, `PR #412` or a short sha for a change              |
| `title`       | for a deploy, what happened, like `deploy succeeded`. For a change, its title |
| `url`         | the link to the run. Empty for `change.live`                                |
| `author`      | for `change.live`: who made the change                                      |
| `actor`       | for a deploy: who started the run on GitHub                                 |
| `finishedAt`  | for a finished deploy: when it finished                                     |
| `targets`     | for `deploy.succeeded`: what the deploy shipped, per target                 |

## What a deploy shipped

`targets` makes a `deploy.succeeded` event useful for a message like "these changes
just went to production". Each entry compares the new commit with the one deployed
before it:

| Field            | Description                                                          |
|------------------|----------------------------------------------------------------------|
| `label`          | the target                                                           |
| `commit`         | the commit this deploy shipped                                       |
| `state`          | the [state](concepts.md#state) of the target: `deplyd`, `verified` or `uncertain` |
| `previousCommit` | the commit deployed before, `null` when that deploy is not among the runs read |
| `previousRunId`  | the run of the deploy before                                         |
| `changes`        | the changes between the two commits in the target's scope, by the author the watch follows, or by everyone with `--anyone`. `null` without a previous commit. Each has the fields of `changes` in [`status --json`](scripting.md#changes) |

[< README](../README.md)
