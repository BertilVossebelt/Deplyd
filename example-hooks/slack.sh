#!/bin/sh
# A deplyd hook: posts each finished deploy to Slack, with what it brought.
#
# Through an incoming webhook, to the channel it was made for:
#
#   export SLACK_WEBHOOK_URL=https://hooks.slack.com/services/...
#
# or through your Slack app's bot token (scope chat:write), to a channel the
# app was invited to, and to each person's DM with the app by member ID. Set
# either or both:
#
#   export SLACK_BOT_TOKEN=xoxb-...
#   export SLACK_CHANNEL='#deploys'
#   export SLACK_USERS=U01ABCDEF,U02GHIJKL
#
# then:
#
#   deplyd hooks add ./example-hooks/slack.sh
#   deplyd hooks test
#
# The changes are grouped by the scope of their conventional commit title, so
# "fix(billing): ..." lands under Billing. Titles without one go under Misc, and
# when no title has one the changes are a plain list.
# Deploys starting and single changes going live are left out; a channel
# wants one message per deploy. Needs jq and curl.
#
# Deplyd hands a hook one JSON event on stdin and nothing else. Copy this and
# change it; it is meant to be a starting point, not a dependency.

set -eu

payload=$(cat)
[ -n "$payload" ] || exit 0

for tool in jq curl; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "deplyd: this hook needs $tool" >&2
    exit 1
  fi
done

kind=$(printf '%s' "$payload" | jq -r '.kind')
case "$kind" in
  deploy.succeeded|deploy.failed) ;;
  *) exit 0 ;;
esac

webhook=${SLACK_WEBHOOK_URL:-}
token=${SLACK_BOT_TOKEN:-}
# Where the bot posts: the channel, then each person's DM.
places=$(printf '%s,%s' "${SLACK_CHANNEL:-}" "${SLACK_USERS:-}" | tr ',' ' ')
if [ -z "$webhook" ] && { [ -z "$token" ] || [ -z "$(echo $places)" ]; }; then
  echo "deplyd: set SLACK_WEBHOOK_URL, or SLACK_BOT_TOKEN with SLACK_CHANNEL or SLACK_USERS" >&2
  exit 1
fi

body=$(printf '%s' "$payload" | jq -c '
  # Slack reads these three as markup.
  def plain: gsub("&"; "&amp;") | gsub("<"; "&lt;") | gsub(">"; "&gt;");
  def link($url; $text): if ($url // "") == "" then ($text | plain) else "<\($url)|\($text | plain)>" end;
  def group: ((.title | capture("^\\w+\\((?<scope>[^)]+)\\)!?:")?) // {scope: "misc"}).scope
    | (.[0:1] | ascii_upcase) + .[1:];
  # Named scopes in order, then Deps and Misc last, the way the list is read.
  def rank: if . == "Deps" then 1 elif . == "Misc" then 2 else 0 end;
  def change:
    # The id goes in front as a link, so the "(#412)" in the title is not needed.
    (.title | gsub("\\s*\\(#[0-9]+\\)"; "") | sub("^(?<type>\\w+)\\([^)]+\\)(?<bang>!?):"; "\(.type)\(.bang):")) as $title
    | .reverted as $reverted
    | "\(link(.url; .id | sub("^PR "; ""))) \($title | plain) by \(.author | plain)"
    | if $reverted then "- ~\(.)~ (reverted)" else "- \(.)" end;

  # A deployment outside Actions links elsewhere, Vercel for one, so it goes by its target.
  (((.url // "") | capture("github\\.com/[^/]+/(?<repo>[^/]+)/")?.repo) // .label // "") as $repo
  | ([$repo, (.environment // "")] | map(select(. != "")) | join(" ")) as $where
  | (if .kind == "deploy.succeeded" then ":white_check_mark:" else ":x:" end) as $icon
  | (if (.actor // "") != "" then " by \(.actor)" else "" end) as $by
  | ((.targets // []) | length) as $count
  | ["*\($where | plain)* \($icon) \(link(.url; .title))\($by)"]
    + (if .kind == "deploy.succeeded" and $count == 0 then ["_What it brought could not be read._"] else [] end)
    + [(.targets // [])[]
        | (if $count > 1 then ["", "*\(.label | plain)*"] else [] end)
          + (if .changes == null then ["_No earlier deploy to compare it with._"]
             elif (.changes | length) == 0 then ["_Nothing new._"]
             # Without conventional commit titles, a plain list rather than one Misc heading.
             elif (.changes | map(group) | unique) == ["Misc"] then [""] + (.changes | map(change))
             else .changes
               | group_by(group)
               | sort_by((.[0] | group | rank), (.[0] | group))
               | map(["", "*\(.[0] | group | plain)*"] + map(change))
               | add
             end)
      ]
    | flatten
    # Plain text rather than blocks: a block holds 3,000 characters, which a big
    # deploy passes, and a message holds 40,000.
    | {text: join("\n")}
')

# The webhook URL and the token are secrets, so they reach curl on stdin as a
# config file rather than as arguments that ps would show.
if [ -n "$webhook" ]; then
  printf 'url = "%s"\n' "$webhook" |
    curl --config - --silent --show-error --fail --max-time 20 \
      -H 'Content-Type: application/json; charset=utf-8' \
      --data "$body" >/dev/null
fi
[ -n "$token" ] || exit 0

# A member ID as the channel posts into that person's DM with the app.
failed=0
for place in $places; do
  message=$(printf '%s' "$body" | jq -c --arg place "$place" '. + {channel: $place}')
  answer=$(printf 'header = "Authorization: Bearer %s"\n' "$token" |
    curl --config - --silent --show-error --fail --max-time 20 \
      -H 'Content-Type: application/json; charset=utf-8' \
      --data "$message" https://slack.com/api/chat.postMessage)
  # Slack answers 200 either way; ok says whether it was posted.
  if [ "$(printf '%s' "$answer" | jq -r '.ok')" != "true" ]; then
    echo "deplyd: Slack refused the message to $place: $(printf '%s' "$answer" | jq -r '.error')" >&2
    failed=1
  fi
done
exit "$failed"
