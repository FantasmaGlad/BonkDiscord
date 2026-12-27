#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

. /usr/lib/bonk-discord/alert.sh

PING=${1:-http://127.0.0.1:8787/ping}
FAILURES=3
STATE=$STATE_DIRECTORY/failures

count=$(cat "$STATE" 2> /dev/null || echo 0)
if curl -fsS --max-time 10 -o /dev/null "$PING"; then
  [ "$count" -lt "$FAILURES" ] || alert "The bot answers again."
  echo 0 > "$STATE"
  exit 0
fi
count=$((count + 1))
echo "$count" > "$STATE"
[ "$count" -ne "$FAILURES" ] || alert "The bot does not answer: $FAILURES checks in a row failed."
