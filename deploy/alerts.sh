# shellcheck shell=bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad

alert() {
  local url
  echo "$1"
  url=$(cat "${CREDENTIALS_DIRECTORY:-}/alert-url" 2> /dev/null) || { echo "no address receives the alerts"; return 0; }
  jq -n --arg content "$1" '{content: $content, allowed_mentions: {parse: []}}' \
    | curl -fsS --max-time 20 -H 'Content-Type: application/json' \
      -K <(printf 'url = "%s"\n' "$url") --data-binary @- \
    || { echo "the alert is not sent" >&2; return 1; }
}

announce() {
  enlist unsent "$1" || alert "$1" || true
}

send_announces() {
  local queue message
  queue=$(recall unsent)
  while [ -n "$queue" ]; do
    message=${queue%%$'\n'*}
    alert "$message" || return 0
    queue=${queue#"$message"}
    queue=${queue#$'\n'}
    remember unsent "$queue" || return 0
  done
}
