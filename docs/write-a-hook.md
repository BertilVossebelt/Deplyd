# Write your first hook

A [hook](concepts.md#hook) is your own script that a watch runs when something
happens, for example when a deploy succeeds. This tutorial walks you through a small
hook that writes each event to a log file. You learn what a hook gets, how to register
it, and how to try it without waiting for a deploy.

You need Deplyd installed. On macOS and Linux the script uses
[jq](https://jqlang.org) to read JSON. On Windows it uses PowerShell, which reads JSON
by itself.

## 1. Write the script

A hook gets each event as one JSON object on stdin. Its output is not shown, except
the first line of its errors when it fails, so this hook appends a line to `deplyd.log`, next to the script. The line holds the
event's `kind` and `label`. The label is the [target](concepts.md#target) the event
is about, or the workflow file for a run that deployed no known target yet.

Create a folder `hooks` and save the script for your system in it.

**macOS and Linux:** `hooks/log-event.sh`

```sh
#!/bin/sh
event=$(cat)
kind=$(printf '%s' "$event" | jq -r .kind)
label=$(printf '%s' "$event" | jq -r .label)
echo "$kind $label" >> "$(dirname "$0")/deplyd.log"
```

Make it executable with `chmod +x hooks/log-event.sh`.

**Windows:** `hooks/log-event.ps1`

```powershell
$hookEvent = [Console]::In.ReadToEnd() | ConvertFrom-Json
"$($hookEvent.kind) $($hookEvent.label)" | Add-Content "$PSScriptRoot/deplyd.log"
```

## 2. Register the script

Register the script with `deplyd hooks add`. On Windows, use the path to
`log-event.ps1` instead. If PowerShell blocks scripts on your machine, allow them first,
as [Hooks](hooks.md) explains.

```output
$ deplyd hooks add ./hooks/log-event.sh

Added /home/ada/project/hooks/log-event.sh

  /home/ada/project/hooks/log-event.sh
```

Every watch on this machine now runs the script, including watches that were already
running. `deplyd list hooks` shows the registered hooks:

```output
$ deplyd list hooks

Hooks (1)
  ✓  /home/ada/project/hooks/log-event.sh

Each is started with one JSON event on stdin, never through a shell.
```

## 3. Try the hook

You don't have to wait for a deploy. `deplyd hooks test` runs every registered hook
with a made-up `deploy.succeeded` event for a target called `API`:

```output
$ deplyd hooks test

Kicked 1 hook(s)
  ✓  /home/ada/project/hooks/log-event.sh
```

The script wrote one line to the log:

```output
$ cat hooks/deplyd.log
deploy.succeeded API
```

[Hook events](hook-events.md) shows the full made-up event, and every field a real
event holds.

## 4. React to one kind of event

A watch sends four kinds of events: `deploy.started`, `deploy.succeeded`,
`deploy.failed` and `change.live`. Most hooks only care about some of them. Change
the script so it only reacts to `deploy.succeeded`, and writes a sentence with the
event's `environment`.

**macOS and Linux:**

```sh
#!/bin/sh
event=$(cat)
kind=$(printf '%s' "$event" | jq -r .kind)
[ "$kind" = "deploy.succeeded" ] || exit 0
label=$(printf '%s' "$event" | jq -r .label)
environment=$(printf '%s' "$event" | jq -r .environment)
echo "$label is live on $environment" >> "$(dirname "$0")/deplyd.log"
```

**Windows:**

```powershell
$hookEvent = [Console]::In.ReadToEnd() | ConvertFrom-Json
if ($hookEvent.kind -ne 'deploy.succeeded') { exit 0 }
"$($hookEvent.label) is live on $($hookEvent.environment)" | Add-Content "$PSScriptRoot/deplyd.log"
```

The script is registered by its path, so you don't have to register it again. Run the
test again:

```output
$ deplyd hooks test

Kicked 1 hook(s)
  ✓  /home/ada/project/hooks/log-event.sh
```

The log now holds the new line under the first one:

```output
$ cat hooks/deplyd.log
deploy.succeeded API
API is live on production
```

From now on, every watch adds a line to the log when a deploy succeeds. Remove the
hook with `deplyd hooks remove ./hooks/log-event.sh`.

## Next

- [Hook events](hook-events.md) lists every field of an event.
- [Set up hooks](hooks.md) has ready-made hooks for desktop notifications and
  Slack.
- [Watch deploys](watching.md) keeps a watch running in the background, so your hooks
  run without an open terminal.

[< README](../README.md)
