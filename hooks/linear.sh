#!/bin/sh
# A deplyd hook: moves the Linear issues of each deployed change to Done.
#
# Set a Linear API key (Settings > Security & access > Personal API keys):
#
#   export LINEAR_API_KEY=lin_api_...
#   export LINEAR_ENVIRONMENT=production   # the default
#
# then:
#
#   deplyd hooks add ./hooks/linear.sh
#
# It acts on a deploy that succeeded in LINEAR_ENVIRONMENT, and only on targets
# whose state is DEPLYD or VERIFIED. Reverted changes are left out. It finds the
# issues Linear linked to the pull request, plus any issue key in the title, and
# moves each to the first completed state of its team. Issues that are already
# completed or canceled stay as they are. Needs jq and curl.
#
# Deplyd hands a hook one JSON event on stdin and nothing else. Use this as it
# is, or copy it and change it to your needs.

set -eu

payload=$(cat)
[ -n "$payload" ] || exit 0

for tool in jq curl; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "deplyd: this hook needs $tool" >&2
    exit 1
  fi
done

[ "$(printf '%s' "$payload" | jq -r '.kind')" = "deploy.succeeded" ] || exit 0

wanted=${LINEAR_ENVIRONMENT:-production}
environment=$(printf '%s' "$payload" | jq -r '.environment // ""')
if [ -n "$environment" ] && [ "$environment" != "$wanted" ]; then
  exit 0
fi

token=${LINEAR_API_KEY:-}
if [ -z "$token" ]; then
  echo "deplyd: set LINEAR_API_KEY" >&2
  exit 1
fi

# The key reaches curl on stdin as a config file, so ps does not show it.
ask_linear() {
  body=$(jq -cn --arg query "$1" --argjson variables "$2" '{query: $query, variables: $variables}')
  printf 'header = "Authorization: %s"\n' "$token" |
    curl --config - --silent --show-error --fail --max-time 20 \
      -H 'Content-Type: application/json' \
      --data "$body" https://api.linear.app/graphql
}

changes=$(printf '%s' "$payload" | jq -c '
  [(.targets // [])[]
    | select(.state == "deplyd" or .state == "verified")
    | (.changes // [])[]
    | select(.reverted | not)]')

pull_requests=$(printf '%s' "$changes" | jq -r '.[].url | select(test("/pull/[0-9]+$"))' | sort -u)
keys=$(printf '%s' "$changes" | jq -r '.[].title | scan("\\b[A-Z][A-Z0-9]+-[0-9]+\\b")')

for url in $pull_requests; do
  answer=$(ask_linear 'query($url: String!) { attachmentsForURL(url: $url) { nodes { issue { identifier } } } }' \
    "$(jq -cn --arg url "$url" '{url: $url}')")
  keys="$keys
$(printf '%s' "$answer" | jq -r '.data.attachmentsForURL.nodes[].issue.identifier // empty')"
done

failed=0
for key in $(printf '%s\n' "$keys" | grep . | sort -u); do
  answer=$(ask_linear 'query($id: String!) { issue(id: $id) { id state { type } team { states(filter: { type: { eq: "completed" } }) { nodes { id position } } } } }' \
    "$(jq -cn --arg id "$key" '{id: $id}')") || continue
  # A title can hold something that looks like a key but is no issue, like UTF-8.
  issue=$(printf '%s' "$answer" | jq -c '.data.issue // empty')
  [ -n "$issue" ] || continue

  case "$(printf '%s' "$issue" | jq -r '.state.type')" in
    completed|canceled) continue ;;
  esac

  done_state=$(printf '%s' "$issue" | jq -r '.team.states.nodes | sort_by(.position) | .[0].id // empty')
  if [ -z "$done_state" ]; then
    echo "deplyd: the team of $key has no completed state" >&2
    failed=1
    continue
  fi

  answer=$(ask_linear 'mutation($id: String!, $state: String!) { issueUpdate(id: $id, input: { stateId: $state }) { success } }' \
    "$(printf '%s' "$issue" | jq -c --arg state "$done_state" '{id: .id, state: $state}')")
  if [ "$(printf '%s' "$answer" | jq -r '.data.issueUpdate.success')" != "true" ]; then
    echo "deplyd: Linear did not move $key: $(printf '%s' "$answer" | jq -r '.errors[0].message // "no reason given"')" >&2
    failed=1
  fi
done
exit "$failed"
