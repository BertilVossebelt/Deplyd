# A deplyd hook: moves the Linear issues of each deployed change to Done.
#
# Set a Linear API key (Settings > Security & access > Personal API keys):
#
#   [Environment]::SetEnvironmentVariable('LINEAR_API_KEY', 'lin_api_...', 'User')
#   [Environment]::SetEnvironmentVariable('LINEAR_ENVIRONMENT', 'production', 'User')   # the default
#
# then:
#
#   deplyd hooks add .\hooks\linear.ps1
#
# It acts on a deploy that succeeded in LINEAR_ENVIRONMENT, and only on targets
# whose state is DEPLYD or VERIFIED. Reverted changes are left out. It finds the
# issues Linear linked to the pull request, plus any issue key in the title, and
# moves each to the first completed state of its team. Issues that are already
# completed or canceled stay as they are.
#
# Deplyd hands a hook one JSON event on stdin and nothing else. Use this as it
# is, or copy it and change it to your needs.

$ErrorActionPreference = 'Stop'

[Console]::InputEncoding = [Text.Encoding]::UTF8
$payload = [Console]::In.ReadToEnd()
if ([string]::IsNullOrWhiteSpace($payload)) { exit 0 }
$event = $payload | ConvertFrom-Json

if ($event.kind -ne 'deploy.succeeded') { exit 0 }

$wanted = if ($env:LINEAR_ENVIRONMENT) { $env:LINEAR_ENVIRONMENT } else { 'production' }
if ($event.environment -and $event.environment -ne $wanted) { exit 0 }

$token = $env:LINEAR_API_KEY
if (-not $token) {
    [Console]::Error.WriteLine('deplyd: set LINEAR_API_KEY')
    exit 1
}

function Invoke-Linear([string]$query, [hashtable]$variables) {
    $body = @{ query = $query; variables = $variables } | ConvertTo-Json -Compress -Depth 5
    $headers = @{ Authorization = $token }
    return Invoke-RestMethod -Method Post -Uri 'https://api.linear.app/graphql' -Headers $headers `
        -ContentType 'application/json; charset=utf-8' -Body ([Text.Encoding]::UTF8.GetBytes($body)) -TimeoutSec 20
}

$changes = @(
    @($event.targets) |
        Where-Object { $_ -and ($_.state -eq 'deplyd' -or $_.state -eq 'verified') } |
        ForEach-Object { @($_.changes) } |
        Where-Object { $_ -and -not $_.reverted }
)

$keys = [Collections.Generic.HashSet[string]]::new()
foreach ($change in $changes) {
    foreach ($match in [regex]::Matches($change.title, '\b[A-Z][A-Z0-9]+-[0-9]+\b')) {
        [void]$keys.Add($match.Value)
    }
}

$pullRequests = @($changes | ForEach-Object { $_.url } | Where-Object { $_ -match '/pull/\d+$' } | Sort-Object -Unique)
foreach ($url in $pullRequests) {
    $query = 'query($url: String!) { attachmentsForURL(url: $url) { nodes { issue { identifier } } } }'
    $answer = Invoke-Linear $query @{ url = $url }
    foreach ($node in @($answer.data.attachmentsForURL.nodes)) {
        if ($node.issue) { [void]$keys.Add($node.issue.identifier) }
    }
}

$failed = 0
foreach ($key in $keys) {
    $query = 'query($id: String!) { issue(id: $id) { id state { type } team { states(filter: { type: { eq: "completed" } }) { nodes { id position } } } } }'
    # A title can hold something that looks like a key but is no issue, like UTF-8.
    try { $issue = (Invoke-Linear $query @{ id = $key }).data.issue } catch { continue }
    if (-not $issue) { continue }
    if ($issue.state.type -eq 'completed' -or $issue.state.type -eq 'canceled') { continue }

    $doneState = @($issue.team.states.nodes | Sort-Object position)[0]
    if (-not $doneState) {
        [Console]::Error.WriteLine("deplyd: the team of $key has no completed state")
        $failed = 1
        continue
    }

    $mutation = 'mutation($id: String!, $state: String!) { issueUpdate(id: $id, input: { stateId: $state }) { success } }'
    $answer = Invoke-Linear $mutation @{ id = $issue.id; state = $doneState.id }
    if (-not $answer.data.issueUpdate.success) {
        [Console]::Error.WriteLine("deplyd: Linear did not move $key")
        $failed = 1
    }
}
exit $failed
