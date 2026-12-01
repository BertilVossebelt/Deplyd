# API usage

GitHub's rate limit is usually 5,000 API requests per hour per token. `deplyd quota`
shows what is left. Responses that never change are cached on disk, up to 2,000 per
repository, so they cost a request only once.

Requests send the ETag of the previous response. When nothing changed, GitHub
answers 304 Not Modified, which does not count against the rate limit. A `watch`
keeps its ETags between polls, so a poll without changes uses no rate limit. ETags
are not kept between commands, so each `status` costs the full count below.

Per command, in GitHub requests. W is the number of deploy workflows the environment
reads. R is the number of runs read: 15 per workflow by default (`--look-back`), until every target is
found and three more runs show nothing new.

| Command                 | Recurring                                                                      | Once                                                    |
|-------------------------|--------------------------------------------------------------------------------|---------------------------------------------------------|
| `status`                | W run lists, R jobs lists, a `git fetch`                                       | 1 log per deploy job, if its workflow deploys an input ref or calls another workflow |
| `status pr`             | W run lists, R jobs lists, 1 for the pull request, a `git fetch` only if the commit is missing | 1 log per deploy job, if its workflow deploys an input ref or calls another workflow |
| `status commit`         | W run lists, R jobs lists, a `git fetch` only if the commit is missing         | 1 log per deploy job, if its workflow deploys an input ref or calls another workflow |
| `status run`            | W run lists, R jobs lists from that run back, a `git fetch`                    | 1 log per deploy job, if its workflow deploys an input ref or calls another workflow |
| `watch`, `watch commit` | per poll: W run lists, R jobs lists, a `git fetch`                             | 1 log per deploy job, if its workflow deploys an input ref or calls another workflow |
| `watch pr`              | per poll: W run lists, R jobs lists, 1 for the pull request, a `git fetch`     | 1 log per deploy job, if its workflow deploys an input ref or calls another workflow |
| `list runs`             | W run lists                                                                    | none                                                    |
| `quota`                 | 2                                                                              | none                                                    |
| `update`                | 1                                                                              | none                                                    |
| anything else           | none                                                                           | none                                                    |

Jobs lists come in batches of 8, so R is rounded up to a multiple of 8. `status`,
`status pr`, `status commit` and the first poll of a `watch` also read the jobs list
of each cancelled run newer than a target. `status pr` and `status commit` read more
runs for a target where the change is not deployed, to see if it was rolled back.

Per option and setting:

| Option or setting                  | Recurring                                                                                    | Once                                                        |
|------------------------------------|----------------------------------------------------------------------------------------------|-------------------------------------------------------------|
| `-E`                               | decides which workflows are read, so W                                                       | none                                                        |
| one workflow, several environments | per environment: 1 deployments list + up to 20 statuses, to sort the runs                    | none                                                        |
| `deployments`                      | per environment: 1 deployments list + 1 status per deployment, up to 20. A watcher skips finished ones | none                                              |
| `syncBranches`                     | 1 per pull request listed that is not merged                                                 | 1 per merged pull request listed                            |
| `groupMergedCommits`               | none                                                                                         | 1 per merge whose subject names no pull request, back to the oldest change on the page. With `syncBranches`, also 1 per pull request whose branch is unknown |
| `verify`                           | 1 GET per address, to your server, not GitHub                                                | none                                                        |
| `--every`                          | sets the poll interval, default 60s                                                          | none                                                        |
| `-J, --json` on `status`           | fewer requests: the pending lists are left out                                               | none                                                        |
| `-A`, `--anyone`, `-D`             | none of their own. More commits listed means more for `syncBranches`, and a page further back in time means more for `groupMergedCommits` | none of their own |
| `-T`, `-S`                         | none                                                                                         | none                                                        |

A merge made outside a pull request names none in its subject, like "Merge branch
'production' into feature". So `groupMergedCommits` asks GitHub about each one,
because such a merge can still be the one that merged a pull request. Developers who
merge the main branch into their own branch make many of these. A first `status` then
asks about each merge since the oldest change on the page. Few changes a week means
a page that reaches far back, and more merges to ask about. `--skip` reads further
back, and `--json` asks about all of them because it lists every change.

More targets can cost more: the runs are read until every target is found. A repo
with no deploy workflows finds its environments in 1 deployments list + 1 status per
environment, on every command.

[< README](../README.md)
