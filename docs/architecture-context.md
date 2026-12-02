# Architecture: context

How Deplyd is built, in three pages that zoom in step by step, after the
[C4 model](https://c4model.com): this page, [containers](architecture-containers.md) and
[components](architecture-components.md).

This page is the widest view: Deplyd and the systems around it. Deplyd runs on your
machine, or in a CI job, and reads from those systems. It changes none of them.

```mermaid
flowchart TD
    you([You, or a CI job])
    deplyd["<b>Deplyd</b>"]

    clone[(your git clone)]
    github[(GitHub API)]
    gh[(GitHub CLI)]
    server[(your servers)]
    hooks[(your hooks)]

    you -->|runs| deplyd
    deplyd -->|reads| clone
    deplyd -->|reads| github
    deplyd -->|token| gh
    deplyd -->|verify| server
    deplyd -->|events| hooks
```

The table says what Deplyd does with each system.

| System        | What Deplyd does with it                                              |
|---------------|-----------------------------------------------------------------------|
| your git clone | reads the history, and fetches so the pending list is current        |
| GitHub API    | reads the deploy runs, their jobs and logs, and pull requests, with GET only |
| GitHub CLI    | takes its token, unless `GITHUB_TOKEN` is set                         |
| your servers  | asks a `verify` endpoint which commit it runs, without the GitHub token |
| your hooks    | runs each one with an event on stdin, during a watch                  |

[< README](../README.md)
