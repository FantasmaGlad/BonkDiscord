# shellcheck shell=bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad

ROOT=${BONK_DISCORD_ROOT:-}
CONFIG=$ROOT/etc/bonk-discord/config.toml

setting() {
  sed -n "s/^$1 = \"\(.*\)\"\$/\1/p" "$CONFIG" | head -n 1
}

local_ping() {
  local listen
  listen=$(setting listen)
  echo "http://${listen:?the configuration has no listen address}/ping"
}

alert() {
  echo "$1"
  jq -n --arg content "$1" '{content: $content, allowed_mentions: {parse: []}}' \
    | curl -fsS --max-time 20 -H 'Content-Type: application/json' \
      -K <(printf 'url = "%s"\n' "$(< "$CREDENTIALS_DIRECTORY/alert-url")") --data-binary @- \
    || { echo "the alert is not sent" >&2; return 1; }
}

keep() {
  printf '%s\n' "$2" > "$1.part"
  mv "$1.part" "$1"
}
