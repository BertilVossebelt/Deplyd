# Explanation

How Deplyd works, and why. Read these pages when you want to understand a result, or
trust it. The terms are in the [Glossary](concepts.md).

## How Deplyd decides

Deplyd first works out how your repo deploys, then decides what is deployed. Read
these two in that order when a report surprises you.

| Page                      | Explains                                        |
|---------------------------|-------------------------------------------------|
| [Auto-configuration](auto-configuration.md) | how Deplyd works out how your repo deploys      |
| [Verdicts](verdicts.md)   | how Deplyd decides what is deployed             |

## Safety

Deplyd runs against your production repos, so it must not be able to change them.
The installers run on your machine, so you should know what they change.

| Page                        | Explains                                        |
|-----------------------------|-------------------------------------------------|
| [Read-only](read-only.md)   | the guards, and where Deplyd writes             |
| [Installers](installers.md) | what the installers check, and which files they change |

## Architecture

Read these pages when you want to know what happens inside Deplyd, or when you work on it.

| Page                                      | Explains                                              |
|-------------------------------------------|-------------------------------------------------------|
| [Context](architecture-context.md)        | Deplyd and the systems around it                      |
| [Containers](architecture-containers.md)  | what runs and what is stored: command, watcher, startup item, config directory |
| [Components](architecture-components.md)  | the parts of the code: CLI, verdict engine, gateway, and how a check runs |
| [Verdict engine](architecture-verdict-engine.md) | the modules that read the repo and GitHub, and decide |
| [Gateway](architecture-gateway.md)        | the modules that reach git, GitHub, processes and files |
| [CLI](architecture-cli.md)                | the modules that parse arguments, run the watch loop and print |
| [Tests](tests.md)                         | how each part is tested without a network             |

[< README](../README.md)
