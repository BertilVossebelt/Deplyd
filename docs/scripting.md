# Scripting

`status pr` and `status commit` exit on their verdict, so no parsing is needed:

```bash
deplyd status pr 412 -E production
[ $? -le 1 ] || echo "not deployed"
```

| Exit | Description                                                  |
|------|--------------------------------------------------------------|
| `0`  | deployed, and every server confirms it: `VERIFIED`           |
| `1`  | deployed, on evidence with nothing shaky about it            |
| `2`  | could not run                                                |
| `3`  | not deployed, including a change no target covers            |
| `4`  | reverted                                                     |
| `5`  | not merged                                                   |
| `6`  | no such pull request, or no access to it                     |
| `7`  | deployed, but a target is `UNCERTAIN`: read the report first |

Accept `0` and `1` to be strict, or only `0` when every target is in `verify`.
`watch` exits on the same codes.

`--json` prints one document and nothing else. `deplyd status --json` lists every target
and change, and exits `0` whenever it could answer at all.

## JSON

| Command                         | Document                                     |
|---------------------------------|----------------------------------------------|
| `status`                        | `author`, `environment`, `targets`, `changes` |
| `status pr`, `status commit`    | `change`, `targets`                          |
| `status run`                    | `runId`, `environment`, `targets`            |
| `watch`                         | one event per line, as handed to [hooks](hooks.md) |

`author` is `null` with `--anyone`. Each entry in `targets` has, among others:

| Field          | Description                                                  |
|----------------|--------------------------------------------------------------|
| `label`        | the target                                                   |
| `environment`  | its environment                                              |
| `commit`       | the deployed commit                                          |
| `state`        | `deplyd`, `verified` or `uncertain`                          |
| `runId`, `runUrl` | the deploy run                                            |
| `scope`        | the paths the target covers                                  |
| `skipped`      | steps the run skipped                                        |
| `server`       | what the `verify` endpoint said, absent without `verify`     |

Each entry in `changes` has `label`, `author`, `id`, `title`, `commit`, `url` and
`reverted`.

`change` in `status pr` has `kind` (`pullRequest` or `commit`), `number`, `title`,
`commit`, `environment`, `status`, `uncertain` and `targets`, one per target with its
own `status`. `status` is one of `verified`, `deplyd`, `not-deplyd`, `reverted`,
`not-merged`, `not-found`, `not-covered` or `commit-missing-locally`.

[< README](../README.md)
