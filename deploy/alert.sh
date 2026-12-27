# shellcheck shell=bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad

alert() {
  local file=$CREDENTIALS_DIRECTORY/alert-url
  echo "$1"
  jq -n --arg content "$1" '{content: $content, allowed_mentions: {parse: []}}' \
    | curl -fsS --max-time 20 -H 'Content-Type: application/json' -K <(printf 'url = "%s"\n' "$(< "$file")") --data-binary @- \
    || echo "the alert is not sent" >&2
}
