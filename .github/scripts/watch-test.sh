#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

SCRIPTS=$(dirname "$(realpath "$0")")
SANDBOX=$(mktemp -d)
trap 'rm -rf "$SANDBOX"' EXIT
export SANDBOX BONK_DISCORD_ROOT=$SANDBOX/host STATE_DIRECTORY=$SANDBOX/state
export RUNTIME_DIRECTORY=$SANDBOX/run CREDENTIALS_DIRECTORY=$SANDBOX/credentials
HOST=$BONK_DISCORD_ROOT
FAILED=0

mkdir -p "$SANDBOX/bin" "$HOST/usr/lib/bonk-discord" "$STATE_DIRECTORY" "$RUNTIME_DIRECTORY" "$CREDENTIALS_DIRECTORY"
"$SCRIPTS/deployed.sh" "$(realpath "${1:-$SCRIPTS/../../deploy}")" watch > "$SANDBOX/watch"
echo "https://alerts.invalid" > "$CREDENTIALS_DIRECTORY/alert-url"
echo '#!/bin/sh' > "$HOST/usr/lib/bonk-discord/bonk-discord"
cat >> "$HOST/usr/lib/bonk-discord/bonk-discord" << 'PROGRAM'
[ "$1" = addresses ] && [ ! -f "$SANDBOX/unreadable" ] || exit 1
printf 'local http://127.0.0.1:9999/ping\npublic https://site.invalid/ping\n'
PROGRAM
printf '%s\n' '#!/usr/bin/env bash' > "$SANDBOX/bin/curl"
cat >> "$SANDBOX/bin/curl" << 'STUB'
replies() {
  local code
  code=$(cat "$SANDBOX/$1" 2> /dev/null || echo 200)
  if [[ $2 == *http_code* ]]; then printf '%s' "$code"; fi
  if [ "$code" = 000 ]; then exit 7; fi
  if [[ $2 == -f* ]] && [ "$code" -ge 400 ]; then exit 22; fi
}
case $* in
  *--data-binary*)
    body=$(cat)
    [ ! -f "$SANDBOX/silent" ] || exit 6
    echo "$body" >> "$SANDBOX/alerts" ;;
  *http://127.0.0.1:9999/ping) replies bot-code "$*" ;;
  *https://site.invalid/ping) replies site-code "$*" ;;
  *) echo "unexpected address: $*" >&2; exit 6 ;;
esac
STUB
chmod 755 "$SANDBOX/bin/curl" "$HOST/usr/lib/bonk-discord/bonk-discord"
touch "$SANDBOX/alerts"

watch_times() {
  local n
  for ((n = 0; n < $1; n++)); do
    PATH=$SANDBOX/bin:$PATH bash "$SANDBOX/watch" > /dev/null 2>&1 || echo "the watch stopped" >&2
  done
}

alerts() {
  local name=$1 expected=$2 count
  count=$(grep -c content "$SANDBOX/alerts" || true)
  if [ "$count" -eq "$expected" ] && { [ $# -lt 3 ] || grep -qF "$3" "$SANDBOX/alerts"; }; then
    echo "OK $name"
  else
    echo "ERROR $name: $count alerts, expected $expected ${3:-}" >&2
    cat "$SANDBOX/alerts" >&2
    FAILED=$((FAILED + 1))
  fi
  : > "$SANDBOX/alerts"
}

watch_times 3
alerts "a bot that answers" 0
echo 503 > "$SANDBOX/bot-code"
watch_times 2
alerts "two failures" 0
watch_times 1
alerts "the third failure" 1 "The bot does not answer: 3"
watch_times 5
alerts "an outage already told" 0
rm "$SANDBOX/bot-code"
watch_times 2
alerts "the return" 1 "The bot answers again"

echo 000 > "$SANDBOX/site-code"
watch_times 3
alerts "a public address that does not answer" 1 "The public address"
rm "$SANDBOX/site-code"
watch_times 1
alerts "the return of the public address" 1 "answers again"
echo 308 > "$SANDBOX/site-code"
watch_times 3
alerts "a public address that leads elsewhere" 1 "The public address"
rm "$SANDBOX/site-code"
watch_times 1
alerts "the return of an address that led elsewhere" 1 "answers again"

echo 503 > "$SANDBOX/bot-code"
touch "$SANDBOX/silent"
watch_times 5
alerts "an alert that cannot leave" 0
rm "$SANDBOX/silent"
watch_times 1
alerts "the alert leaves later" 1 "The bot does not answer: 6"
echo "2000 560" > "$STATE_DIRECTORY/bot"
watch_times 1
alerts "a reminder after a day" 1 "2001 checks"
: > "$STATE_DIRECTORY/bot"
rm "$SANDBOX/bot-code"
watch_times 1
alerts "an empty state is no return" 0

touch "$SANDBOX/unreadable"
watch_times 4
alerts "a configuration that is not read" 1 "The configuration of the bot is not read: 3"
rm "$SANDBOX/unreadable"
watch_times 2
alerts "a configuration that is read again" 1 "is read again"

ln -s /dev/full "$STATE_DIRECTORY/bot.part"
echo 503 > "$SANDBOX/bot-code"
watch_times 6
alerts "an outage on a full disk" 1 "The bot does not answer: 3"
rm "$STATE_DIRECTORY/bot.part"
watch_times 2
alerts "an outage already told before the disk is freed" 0
rm "$SANDBOX/bot-code"
watch_times 2
alerts "the return on a freed disk" 1 "The bot answers again"

[ "$FAILED" -eq 0 ]
