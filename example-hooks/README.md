# Example hooks

Starting points, not dependencies. Copy one and change it.

| Script       | Where the notification lands                              |
|--------------|-----------------------------------------------------------|
| `notify.ps1` | Windows Action Center, via WinRT toast                    |
| `notify.sh`  | macOS Notification Center, or a Linux notification daemon |
| `slack.ps1`  | Slack, one message per deploy                             |
| `slack.sh`   | the same, with `jq` and `curl`                            |

## Desktop notifications

```bash
deplyd hooks add ./example-hooks/notify.sh    # or notify.ps1 on Windows
deplyd hooks test                             # kick it with a made-up event
deplyd watch --background
```

Both read one JSON event on stdin and nothing else. `notify.sh` uses `jq` when
it is there and a plain substitution when it is not; the fallback reads a flat
object and undoes `\"` and `\\`, which a revert's title carries, but leaves other
escapes such as `\n` as they are.

They exit non-zero when there is no notifier to reach, so `deplyd hooks test`
tells you before a watcher does.

## Slack

One message per finished deploy, with what it brought, grouped by the scope of
each conventional commit title. Titles without a scope go under Misc. If no title
has a scope, the changes are a plain list. Deploys starting and single changes
going live are left out.

### A Slack app

At [api.slack.com/apps](https://api.slack.com/apps), choose **Create New App**,
then **Paste a manifest**, and pick your workspace:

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

Install it to the workspace. Its token, starting with `xoxb-`, is under
**OAuth & Permissions** as the **Bot User OAuth Token**.

### Where it posts

Set the token and at least one place to post. Both can be set.

| Variable          |                                                                     |
|-------------------|---------------------------------------------------------------------|
| `SLACK_BOT_TOKEN` | the app's bot token                                                 |
| `SLACK_CHANNEL`   | a channel ID, from the channel's **About** tab; `/invite @Deplyd` there first |
| `SLACK_USERS`     | member IDs, comma-separated; each person gets it in their DM with the app |

An incoming webhook in `SLACK_WEBHOOK_URL` works too, without the app's token.
It posts to the one channel it was made for.

### Running it

On Windows, set the variables for your account, so a background watcher sees
them too:

```powershell
[Environment]::SetEnvironmentVariable('SLACK_BOT_TOKEN', 'xoxb-...', 'User')
[Environment]::SetEnvironmentVariable('SLACK_CHANNEL', 'C0123456789', 'User')
deplyd hooks add .\example-hooks\slack.ps1
deplyd hooks test
deplyd watch --background --anyone -E staging
```

Open a new terminal after setting them; a running one keeps the old
environment. On macOS and Linux, export them in your shell profile and use
`slack.sh`, which needs `jq` and `curl`.

A watcher copies the environment it starts with, so it has to be restarted with
`deplyd watch restart` to see a changed token or channel.

On a server, use `--at-boot` instead of `--background`, so the watcher comes
back when the machine restarts, whether anyone logs in or not:

```powershell
deplyd watch --at-boot --anyone -E staging
```

It runs under the user account that set it up, and uses the variables and
hooks of that account. The main [README](../README.md#at-boot-on-a-server) has
the details.
