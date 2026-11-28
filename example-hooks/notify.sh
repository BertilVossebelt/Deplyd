#!/bin/sh
# A deplyd hook: one desktop notification per event.
#
#   deplyd hooks add ./example-hooks/notify.sh
#   deplyd hooks test
#
# macOS goes through osascript into Notification Center; Linux through
# notify-send into whatever notification daemon the desktop runs. Both leave
# something you can look at later rather than a dialog you have to dismiss.
#
# Deplyd hands a hook one JSON event on stdin and nothing else. Copy this and
# change it; it is meant to be a starting point, not a dependency.

set -eu

payload=$(cat)
[ -n "$payload" ] || exit 0

# jq if it is here, a plain substitution if it is not. The fallback reads one
# flat object and undoes \" and \\, which a revert's title carries, but leaves
# other escapes such as \n or é as they are.
field() {
  if command -v jq >/dev/null 2>&1; then
    printf '%s' "$payload" | jq -r ".$1 // empty"
  else
    # \\ goes through a byte no title carries, so it cannot pair with a quote.
    soh=$(printf '\001')
    printf '%s' "$payload" |
      sed -n "s/.*\"$1\":\"\([^\"\\\\]*\(\\\\.[^\"\\\\]*\)*\)\".*/\1/p" |
      sed -e "s/\\\\\\\\/$soh/g" -e 's/\\"/"/g' -e "s/$soh/\\\\/g"
  fi
}

kind=$(field kind)
label=$(field label)
title=$(field title)
# Empty when the repository has no environments.
environment=$(field environment)
to=${environment:+ to $environment}
on=${environment:+ on $environment}
in=${environment:+ in $environment}

case "$kind" in
  deploy.started)   headline="Deploying $label$to" ;;
  deploy.succeeded) headline="$label is live$on" ;;
  deploy.failed)    headline="$label failed to deploy$to" ;;
  change.live)      headline="Your change is live on $label$in" ;;
  *)                headline="$label: $kind" ;;
esac

if command -v osascript >/dev/null 2>&1; then
  # Handed over as arguments rather than written into the script, so a commit
  # title cannot become AppleScript of its own.
  osascript - "$headline" "$title" <<'EOF'
on run argv
  display notification (item 2 of argv) with title (item 1 of argv)
end run
EOF
  exit 0
fi

if command -v notify-send >/dev/null 2>&1; then
  # A failure is worth interrupting for; everything else can wait its turn.
  urgency=normal
  [ "$kind" = "deploy.failed" ] && urgency=critical
  # The logo next to this script, if you copied it along.
  logo="$(cd "$(dirname "$0")" && pwd)/deplyd.png"
  [ -f "$logo" ] || logo=
  notify-send --app-name=deplyd --icon="$logo" --urgency="$urgency" -- "$headline" "$title"
  exit 0
fi

echo "deplyd: no notifier here (wanted osascript or notify-send)" >&2
echo "  $headline - $title" >&2
exit 1
