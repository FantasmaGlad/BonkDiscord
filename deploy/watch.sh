#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

. "${BONK_DISCORD_ROOT:-}/usr/lib/bonk-discord/common.sh"

FAILURES=3
REMINDER=1440

probe() {
  local file=$STATE_DIRECTORY/$1 url=$2 what=$3 count=0 told=0
  if [ -f "$file" ]; then read -r count told < "$file" || true; fi
  [[ $count =~ ^[0-9]+$ ]] || count=0
  [[ $told =~ ^[0-9]+$ ]] || told=0
  if curl -fsS --max-time 10 -o /dev/null "$url"; then
    if [ "$told" -eq 0 ] || alert "$what answers again."; then
      keep "$file" "0 0"
    fi
    return
  fi
  count=$((count + 1))
  if [ "$count" -ge "$FAILURES" ] && { [ "$told" -eq 0 ] || [ $((count - told)) -ge "$REMINDER" ]; }; then
    if alert "$what does not answer: $count checks in a row failed."; then told=$count; fi
  fi
  keep "$file" "$count $told"
}

probe bot "$(local_ping)" "The bot"
probe site "$(setting site)/ping" "The public address of the bot"
