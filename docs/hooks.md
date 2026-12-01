# Hooks

A watcher can kick your own scripts when something happens. Register them once;
each one gets every event as a single JSON object on stdin.

```bash
deplyd hooks add ./notify.sh   # register
deplyd list hooks              # list them
deplyd hooks test              # kick them all with a made-up event
deplyd hooks remove ./notify.sh
```

| Field         | Description                                                            |
|---------------|------------------------------------------------------------------------|
| `kind`        | `deploy.started`, `deploy.succeeded`, `deploy.failed` or `change.live` |
| `environment` | which environment the watcher looks at, absent when there is none      |
| `label`       | which target it concerns                                               |
| `id`          | a run id, a pull request number, or a short sha                        |
| `title`       | the run's or the change's title                                        |
| `url`         | link to the run or the change                                          |
| `author`      | who wrote the change, absent for a deploy                              |
| `actor`       | who started the deploy run, absent for a change                        |
| `finishedAt`  | when the deploy finished, absent while it runs and for a change        |
| `targets`     | `deploy.succeeded` only: the changes it shipped, shaped as `status run --json` |

[example-hooks/](../example-hooks/) has working examples to copy:

| Script                     | Description                                           |
|----------------------------|-------------------------------------------------------|
| `notify.ps1`, `notify.sh`  | a desktop notification on Windows, macOS or Linux     |
| `slack.ps1`, `slack.sh`    | a Slack message per deploy, with the changes it shipped |

[example-hooks/README.md](../example-hooks/README.md) explains how to set them up,
including the Slack app.

A hook times out after 30 seconds. One that fails is reported and the
watch carries on. Running watchers pick up hooks you add or remove later.

[< README](../README.md)
