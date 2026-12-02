# How-to guides

Each guide shows the steps to one goal. Use them when you know what you want to do,
and want to know how. New to Deplyd? Do the [tutorial](getting-started.md) first.

## Set up

Install Deplyd, and make sure it reads your repo correctly. Start with Install. Use
Correct the configuration when a report looks wrong, and Verify against your server when
you want proof from your server.

| Guide                                         | Use it to                                                |
|-----------------------------------------------|----------------------------------------------------------|
| [Install](install.md)                         | install from source or unattended, sign in, update or uninstall |
| [Correct the configuration](correct-configuration.md) | fix a missing target or a wrong environment              |
| [Verify against your server](verify.md)       | confirm the server runs the deployed commit              |

## Daily use

Keep an eye on deploys, and look back at what they changed.

| Guide                                              | Use it to                                                   |
|----------------------------------------------------|-------------------------------------------------------------|
| [Watch deploys](watching.md)                       | keep a watch running in the background, at login or at boot |
| [Find what a deploy shipped](find-what-shipped.md) | list the changes one deploy run brought                     |

## Problems

Get Deplyd working again when it stops with a message instead of a report.

| Guide                              | Use it to                                              |
|------------------------------------|--------------------------------------------------------|
| [Troubleshoot](troubleshoot.md)    | find the cause of an error message, and fix it         |

## Automation

Let a hook, a script or a CI job act on a deploy.

| Guide                            | Use it to                                                         |
|----------------------------------|-------------------------------------------------------------------|
| [Set up hooks](hooks.md)         | run your own script on each deploy, for example to send a Slack message |
| [Wait for a deploy in CI](ci.md) | hold a CI job until a change is live                              |

## Work on Deplyd

For changing Deplyd itself, not for using it.

| Guide                            | Use it to                                            |
|----------------------------------|------------------------------------------------------|
| [Develop Deplyd](development.md) | build Deplyd from source, run the checks and release |

[< README](../README.md)
