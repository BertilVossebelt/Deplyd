# A deplyd hook: posts each finished deploy to Slack, with what it brought.
#
# Through an incoming webhook, to the channel it was made for:
#
#   [Environment]::SetEnvironmentVariable('SLACK_WEBHOOK_URL', 'https://hooks.slack.com/services/...', 'User')
#
# or through your Slack app's bot token (scope chat:write), to a channel the
# app was invited to, and to each person's DM with the app by member ID. Set
# either or both:
#
#   [Environment]::SetEnvironmentVariable('SLACK_BOT_TOKEN', 'xoxb-...', 'User')
#   [Environment]::SetEnvironmentVariable('SLACK_CHANNEL', '#deploys', 'User')
#   [Environment]::SetEnvironmentVariable('SLACK_USERS', 'U01ABCDEF,U02GHIJKL', 'User')
#
# then:
#
#   deplyd hooks add .\example-hooks\slack.ps1
#   deplyd hooks test
#
# The changes are grouped by the scope of their conventional commit title, so
# "fix(billing): ..." lands under Billing. Titles without one go under Misc, and
# when no title has one the changes are a plain list.
# Deploys starting and single changes going live are left out; a channel
# wants one message per deploy.
#
# Deplyd hands a hook one JSON event on stdin and nothing else. Copy this and
# change it; it is meant to be a starting point, not a dependency.

$ErrorActionPreference = 'Stop'

[Console]::InputEncoding = [Text.Encoding]::UTF8
$payload = [Console]::In.ReadToEnd()
if ([string]::IsNullOrWhiteSpace($payload)) { exit 0 }
$event = $payload | ConvertFrom-Json

if ($event.kind -ne 'deploy.succeeded' -and $event.kind -ne 'deploy.failed') { exit 0 }

$webhook = $env:SLACK_WEBHOOK_URL
$token = $env:SLACK_BOT_TOKEN
$users = @("$env:SLACK_USERS".Split(',') | ForEach-Object { $_.Trim() } | Where-Object { $_ })
# Where the bot posts: the channel, then each person's DM.
$places = @(@($env:SLACK_CHANNEL) + $users | Where-Object { $_ })
if (-not $webhook -and -not ($token -and $places.Count -gt 0)) {
    [Console]::Error.WriteLine('deplyd: set SLACK_WEBHOOK_URL, or SLACK_BOT_TOKEN with SLACK_CHANNEL or SLACK_USERS')
    exit 1
}

# Slack reads these three as markup.
function Format-Plain([string]$text) {
    return $text.Replace('&', '&amp;').Replace('<', '&lt;').Replace('>', '&gt;')
}

function Format-Link([string]$url, [string]$text) {
    if (-not $url) { return Format-Plain $text }
    return "<$url|$(Format-Plain $text)>"
}

# The repository's name, from the run's address. A deployment outside Actions
# links elsewhere, Vercel for one, so it goes by its target instead.
$repo = $event.label
if ($event.url -match 'github\.com/[^/]+/([^/]+)/') { $repo = $Matches[1] }
$where = (@($repo, $event.environment) | Where-Object { $_ }) -join ' '

$icon = if ($event.kind -eq 'deploy.succeeded') { ':white_check_mark:' } else { ':x:' }
$by = if ($event.actor) { " by $($event.actor)" } else { '' }
$lines = @("*$(Format-Plain $where)* $icon $(Format-Link $event.url $event.title)$by")

function Get-Group($change) {
    if ($change.title -notmatch '^\w+\(([^)]+)\)!?:') { return 'Misc' }
    $scope = $Matches[1]
    return $scope.Substring(0, 1).ToUpper() + $scope.Substring(1)
}

function Format-Change($change) {
    # The id goes in front as a link, so the "(#412)" in the title is not needed.
    $title = ($change.title -replace '\s*\(#\d+\)', '').Trim()
    $title = $title -replace '^(\w+)\([^)]+\)(!?):', '$1$2:'
    $id = $change.id -replace '^PR ', ''
    $line = "$(Format-Link $change.url $id) $(Format-Plain $title) by $(Format-Plain $change.author)"
    if ($change.reverted) { return "- ~$line~ (reverted)" }
    return "- $line"
}

$targets = @($event.targets | Where-Object { $_ })
if ($event.kind -eq 'deploy.succeeded' -and $targets.Count -eq 0) {
    $lines += '_What it brought could not be read._'
}

foreach ($target in $targets) {
    if ($targets.Count -gt 1) { $lines += ''; $lines += "*$(Format-Plain $target.label)*" }
    if ($null -eq $target.changes) {
        $lines += '_No earlier deploy to compare it with._'
        continue
    }
    $changes = @($target.changes)
    if ($changes.Count -eq 0) {
        $lines += '_Nothing new._'
        continue
    }

    # Named scopes in order, then Deps and Misc last, the way the list is read.
    $groups = @($changes | Group-Object { Get-Group $_ } | Sort-Object {
        switch ($_.Name) { 'Deps' { 1 } 'Misc' { 2 } default { 0 } }
    }, Name)

    # A repository without conventional commit titles gets a plain list, not
    # one Misc heading over everything.
    if ($groups.Count -eq 1 -and $groups[0].Name -eq 'Misc') {
        $lines += ''
        foreach ($change in $changes) { $lines += Format-Change $change }
        continue
    }
    foreach ($group in $groups) {
        $lines += ''
        $lines += "*$(Format-Plain $group.Name)*"
        foreach ($change in $group.Group) { $lines += Format-Change $change }
    }
}

# Plain text rather than blocks: a block holds 3,000 characters, which a big
# deploy passes, and a message holds 40,000.
$text = $lines -join "`n"
$json = 'application/json; charset=utf-8'

if ($webhook) {
    $bytes = [Text.Encoding]::UTF8.GetBytes((@{ text = $text } | ConvertTo-Json -Compress))
    Invoke-RestMethod -Method Post -Uri $webhook -Body $bytes -ContentType $json | Out-Null
}
if (-not $token) { exit 0 }

# A member ID as the channel posts into that person's DM with the app.
$failed = $false
foreach ($place in $places) {
    $bytes = [Text.Encoding]::UTF8.GetBytes((@{ channel = $place; text = $text } | ConvertTo-Json -Compress))
    $headers = @{ Authorization = "Bearer $token" }
    $answer = Invoke-RestMethod -Method Post -Uri 'https://slack.com/api/chat.postMessage' -Headers $headers -Body $bytes -ContentType $json
    # Slack answers 200 either way; ok says whether it was posted.
    if (-not $answer.ok) {
        [Console]::Error.WriteLine("deplyd: Slack refused the message to ${place}: $($answer.error)")
        $failed = $true
    }
}
if ($failed) { exit 1 }
