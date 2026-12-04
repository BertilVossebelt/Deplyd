# Context

How Deplyd is built, in three pages that zoom in step by step, after the
[C4 model](https://c4model.com): this page, [containers](architecture-containers.md) and
[components](architecture-components.md).

This page is the widest view: Deplyd and the systems around it. Deplyd runs on your
machine, or in a CI job, and reads from those systems. It changes none of them. Only `git fetch` updates the
remote-tracking refs in your own clone.

![Deplyd with the people and systems around it](images/diagrams/context-light.svg#only-light)
![Deplyd with the people and systems around it](images/diagrams/context-dark.svg#only-dark)

The table says what Deplyd does with each system.

| System        | What Deplyd does with it                                              |
|---------------|-----------------------------------------------------------------------|
| your git clone | reads the history, and fetches so the pending list is current        |
| GitHub API    | reads the deploy runs, their jobs and logs, and pull requests, with GET only |
| GitHub CLI    | takes its token, unless `GITHUB_TOKEN` is set                         |
| your servers  | asks a `verify` endpoint which commit it runs, without the GitHub token |
| your hooks    | runs each one with an event on stdin, during a watch                  |

[< README](../README.md)
