# API usage

Deplyd reads everything from the GitHub API, and GitHub limits how many requests a
token can make. The rate limit is usually 5,000 API requests per hour per token. The
token is shared with everything else that uses it, like the GitHub CLI. This page lists
what each command costs, so you can tell how far a token goes.

`deplyd quota` shows what is left of the rate limit.

## Caching

Deplyd avoids requests where it can, in two ways.

**Facts that cannot change** are cached on disk, up to 2,000 per repository. Examples
are the commit a finished job checked out, and the branch of a merged pull request.
The jobs lists are not cached, so each command asks for them again.

> [!NOTE]
> **Why cache only what cannot change?**
> A cached fact that later changes gives a wrong verdict. So the list of runs is never
> cached, and a new deploy always shows up. A commit that was only guessed is not
> cached either, because more history in your clone can change the guess.

**ETags.** Requests send the ETag of the previous response. When nothing changed,
GitHub answers 304 Not Modified, which does not count against the rate limit. A
`watch` keeps its ETags between polls, so a list that did not change costs no rate
limit. Job logs are not sent with an ETag.
ETags are not kept between commands, so each `status` costs the full count below.

## Per command

Two letters stand for numbers that depend on your repository:

- **W** is the number of deploy workflows the environment reads.
- **R** is the number of runs read: 15 runs per deploy workflow by default (`--look-back`). Deplyd
  stops reading a workflow early once three of its runs in a row show no new target
  and no target is missing.

The table lists the requests each command makes.

| Command                 | Requests                                                                         |
|-------------------------|----------------------------------------------------------------------------------|
| `status`                | W run lists, R jobs lists, a `git fetch`                                         |
| `status pr`             | W run lists, R jobs lists, 1 for the pull request, a `git fetch` only if the commit is missing |
| `status commit`         | W run lists, R jobs lists, a `git fetch` only if the commit is missing           |
| `status run`            | W run lists, R jobs lists from that run back, a `git fetch`                      |
| `watch`, `watch commit` | per poll: W run lists, R jobs lists, a `git fetch`                               |
| `watch pr`              | per poll: W run lists, R jobs lists, 1 for the pull request, a `git fetch`       |
| `list runs`             | W run lists                                                                      |
| `quota`                 | 2                                                                                |
| `update`                | 1                                                                                |
| anything else           | none                                                                             |

A `git fetch` talks to GitHub over git, not the API, so it does not count against the
rate limit.

Every `status` and `watch` command can also cost 1 log per deploy job, if its
workflow deploys an input ref or calls another workflow. When the log names the
commit exactly and the run is finished, Deplyd caches that commit, so the log costs a
request only once. Otherwise it reads the log again on every command.

Some details change R:

- Jobs lists are asked for in batches of 8, so R can be a few more than the runs
  Deplyd needs.
- A jobs list holds up to 100 jobs. A run with more jobs costs one more jobs list
  per 100 jobs.
- `status`, `status pr`, `status commit` and every poll of a `watch` also read the
  jobs list of each cancelled run newer than a target.
- `status pr` and `status commit` read more runs for a target where the change is not
  deployed, to see if it was rolled back.

## Repository layout

How the repository deploys also changes the count.

- **More targets** can cost more: the runs are read until every target is found.
- **One workflow, several environments**: per environment, 1 deployments list + up to
  20 statuses, to sort the runs.
- **No deploy workflows**: the environments are found in 1 deployments list + 1 status
  per environment, on every command.

## Options

These options change the number of requests.

| Option                 | Effect on requests                                                         |
|------------------------|----------------------------------------------------------------------------|
| `--environment`        | decides which workflows are read, so W                                     |
| `--every`              | sets the poll interval, default 60s                                        |
| `--json` on `status`   | lists every change instead of one page, so `syncBranches` and `groupMergedCommits` can cost more |
| `--author`, `--anyone`, `--depth` | none of their own. More commits listed means more for `syncBranches`, and a page further back in time means more for `groupMergedCommits` |
| `--take`, `--skip`     | none                                                                       |

## Settings

Some settings in [`.deplyd.json`](configuration.md) cost requests of their own.
"Recurring" is paid on every command or poll. "Once" is cached after the first time.

| Setting              | Recurring                                                     | Once                                     |
|----------------------|---------------------------------------------------------------|------------------------------------------|
| `deployments`        | per environment: 1 deployments list + 1 status per deployment, up to 20. A watch skips finished ones on later polls | none |
| `syncBranches`       | 1 per pull request listed that is not merged                  | 1 per merged pull request listed         |
| `groupMergedCommits` | none                                                          | 1 per merge whose subject names no pull request, back to the oldest change on the page. With `syncBranches`, also 1 per pull request whose branch is unknown |
| `verify`             | 1 GET per address, to your server, not GitHub                 | none                                     |

### Merges without a pull request

`groupMergedCommits` can cost the most. A merge made outside a pull request names
no pull request in its subject, like "Merge branch 'production' into feature". Such a merge can
still be the one that merged a pull request, so `groupMergedCommits` asks GitHub about
each one.

Developers who merge the main branch into their own branch make many of these. A first
`status` then asks about each merge since the oldest change on the page. With few changes a
week, a page reaches further back, so there are more merges to ask about. `--skip` reads
further back. `--json` asks about every merge, because it lists every change.

[< README](../README.md)
