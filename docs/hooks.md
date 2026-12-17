# Set up hooks

A hook is your own script that a watch runs when something happens. For example when
a deploy starts, succeeds or fails, or when a change goes live. Use hooks to send a
desktop notification, post in Slack, or start anything else that should follow a
deploy.

Hooks run during [`deplyd watch`](watching.md), in the foreground and in the
background. `status` never runs them.

## Register a script

A hook gets each event as one JSON object on stdin. [Hook events](hook-events.md) lists
what an event holds.

Register the script once. Every watch on this machine then runs it, including watches
that were already running.

```bash
deplyd hooks add ./notify.sh      # register
deplyd list hooks                 # list them
deplyd hooks test                 # run them all with a made-up event
deplyd hooks remove ./notify.sh   # remove
```

`deplyd hooks test` sends a made-up `deploy.succeeded` event, so you can try a script
without waiting for a deploy.

A hook times out after 30 seconds. A hook that fails is reported, except with `--json`,
and the watch continues.

On Windows, PowerShell blocks scripts until you allow them, so a `.ps1` hook fails on
a new machine. Deplyd then reports that the execution policy blocks it. Allow scripts
for your account once:

```powershell
Set-ExecutionPolicy -Scope CurrentUser RemoteSigned
```

`RemoteSigned` is enough for a hook from a cloned repo or one you wrote, because those
are local files.

> [!NOTE]
> **Why stdin, and no shell?**
> Nothing in an event, like a pull request title, can become a command. And other
> processes on the machine can see arguments and environment variables, but not
> stdin. A hook that hangs is stopped after 30 seconds, with everything it started,
> because a watch that stops watching is worse than a hook that does not finish.

## The included hooks

Deplyd comes with ready-made hooks in [hooks/](../hooks/). You can use them as they are, or
copy one and change it to your needs.

| Script                    | Description                                             |
|---------------------------|---------------------------------------------------------|
| `notify.ps1`, `notify.sh` | a desktop notification on Windows, macOS or Linux       |
| `slack.ps1`, `slack.sh`   | a Slack message per deploy, with the changes it shipped |
| `linear.ps1`, `linear.sh` | moves the Linear issues of deployed changes to Done     |

The installers do not install them, so download the one you want first. On macOS and
Linux a `.sh` hook runs as itself, so it has to be executable.

**macOS and Linux**

```bash
curl -fsSL https://raw.githubusercontent.com/BertilVossebelt/Deplyd/main/hooks/notify.sh -o ~/notify.sh
chmod +x ~/notify.sh
```

**Windows**

```powershell
irm https://raw.githubusercontent.com/BertilVossebelt/Deplyd/main/hooks/notify.ps1 -OutFile $HOME\notify.ps1
```

### Desktop notifications

`notify.ps1` shows a Windows notification. `notify.sh` uses macOS Notification Center,
or the notification daemon on Linux. Register the script, try it, and start a watch:

```bash
deplyd hooks add ~/notify.sh    # or notify.ps1 on Windows
deplyd hooks test
deplyd watch --background
```

Both scripts exit with an error when they cannot reach a notifier. So
`deplyd hooks test` tells you right away, instead of a watcher failing later.
`notify.sh` uses `jq` when it is installed, and works without it.

### Slack

`slack.ps1` and `slack.sh` post one message per finished deploy, with the changes it
shipped. The changes are grouped by the scope of their conventional commit title, so
`fix(billing): ...` lands under Billing. Titles without a scope go under Misc. When no
title has a scope, the changes are a plain list. Deploys that start and single changes
that go live are not posted. `slack.sh` needs `jq` and `curl`.

**1. Create a Slack app.** At [api.slack.com/apps](https://api.slack.com/apps), choose
**Create New App**, then **Paste a manifest**, and pick your workspace:

```json
{
  "display_information": {
    "name": "Deplyd",
    "description": "Posts each deploy with what it brought."
  },
  "features": {
    "app_home": {
      "messages_tab_enabled": true,
      "messages_tab_read_only_enabled": true
    },
    "bot_user": { "display_name": "Deplyd", "always_online": true }
  },
  "oauth_config": { "scopes": { "bot": ["chat:write", "im:write"] } }
}
```

Install the app to the workspace. Its token, starting with `xoxb-`, is under
**OAuth & Permissions** as the **Bot User OAuth Token**.

**2. Choose where it posts.** Set the token and at least one place to post. You can
set both places.

| Variable          | Description                                                          |
|-------------------|----------------------------------------------------------------------|
| `SLACK_BOT_TOKEN` | the app's bot token                                                  |
| `SLACK_CHANNEL`   | a channel ID, from the channel's **About** tab. Run `/invite @Deplyd` in that channel first |
| `SLACK_USERS`     | member IDs, comma-separated. Each person gets the message in their DM with the app |

An incoming webhook in `SLACK_WEBHOOK_URL` works too, without the app's token. It
posts to the one channel it was made for.

**3. Run it.** On Windows, set the variables for your account, so a background
watcher sees them too:

```powershell
[Environment]::SetEnvironmentVariable('SLACK_BOT_TOKEN', 'xoxb-...', 'User')
[Environment]::SetEnvironmentVariable('SLACK_CHANNEL', 'C0123456789', 'User')
deplyd hooks add $HOME\slack.ps1
deplyd hooks test
deplyd watch --background --anyone --environment staging
```

Open a new terminal after you set them, because a running terminal keeps the old
environment. On macOS and Linux, export the variables in your shell profile and use
`slack.sh`.

A watcher keeps the environment it started with. After you change the token or the
channel, run `deplyd watch restart` so the watcher sees the new values.

On a server, use `--at-boot` instead of `--background`. The watcher then comes back
when the machine restarts, whether anyone logs in or not. See
[At boot](watching.md#at-boot).

### Linear

`linear.ps1` and `linear.sh` move the Linear issues of each deployed change to Done.
They act on `deploy.succeeded` in one environment, `production` unless you set
`LINEAR_ENVIRONMENT`. They only act on targets whose [state](concepts.md#state) is
`DEPLYD` or `VERIFIED`, and they leave reverted changes out.

The hook finds the issues that Linear linked to the pull request through its GitHub
integration, plus any issue key in the change's title, like `ACME-101`. Each issue
moves to the first completed state of its team. An issue that is already completed or
canceled stays as it is. `linear.sh` needs `jq` and `curl`.

Create a personal API key in Linear under **Settings → Security & access**. On
Windows, set it for your account and register the hook:

```powershell
[Environment]::SetEnvironmentVariable('LINEAR_API_KEY', 'lin_api_...', 'User')
deplyd hooks add $HOME\linear.ps1
deplyd watch --background --environment production
```

The watch only lists your own changes in a deploy event, so the hook only moves the
issues of your changes. Add `--anyone` to move the issues of every change. On macOS
and Linux, export the variable in your shell profile and use `linear.sh`.

`deplyd hooks test` sends a made-up event with made-up pull requests, so Linear finds
no issues for it. Watch a real deploy to see the hook work.

## Write your own

Any script or program can be a hook. It gets one event as JSON on stdin.
[Hook events](hook-events.md) lists what an event holds, and the included hooks show
how to read it. The tutorial [Write your first hook](write-a-hook.md) builds one step by step.

[< README](../README.md)
