#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

DEPLOY=$(realpath "${1:-$(dirname "$0")/../../deploy}")
SANDBOX=$(mktemp -d)
trap 'rm -rf "$SANDBOX"' EXIT
export SANDBOX BONK_DISCORD_ROOT=$SANDBOX/host STATE_DIRECTORY=$SANDBOX/state CREDENTIALS_DIRECTORY=$SANDBOX/credentials
HOST=$BONK_DISCORD_ROOT
FAILED=0

script() {
  if [ -f "$DEPLOY/$1.sh" ]; then echo "$DEPLOY/$1.sh"; else echo "$DEPLOY/$1"; fi
}

mkdir -p "$SANDBOX/bin" "$HOST"/{etc/bonk-discord,usr/lib/bonk-discord} "$STATE_DIRECTORY" "$CREDENTIALS_DIRECTORY"
echo "https://alerts.invalid" > "$CREDENTIALS_DIRECTORY/alert-url"
printf 'listen = "127.0.0.1:9999"\n\n[discord]\nsite = "https://site.invalid"\n' > "$HOST/etc/bonk-discord/config.toml"
cp "$(script common)" "$HOST/usr/lib/bonk-discord/common.sh"
printf '%s\n' '#!/usr/bin/env bash' > "$SANDBOX/bin/curl"
cat >> "$SANDBOX/bin/curl" << 'STUB'
case $* in
  *--data-binary*)
    body=$(cat)
    [ ! -f "$SANDBOX/silent" ] || exit 6
    echo "$body" >> "$SANDBOX/alerts" ;;
  *http://127.0.0.1:9999/ping) [ ! -f "$SANDBOX/bot-down" ] ;;
  *https://site.invalid/ping) [ ! -f "$SANDBOX/site-down" ] ;;
  *) echo "unexpected address: $*" >&2; exit 6 ;;
esac
STUB
chmod 755 "$SANDBOX/bin/curl"
touch "$SANDBOX/alerts"

watch_times() {
  local n
  for ((n = 0; n < $1; n++)); do
    PATH=$SANDBOX/bin:$PATH bash "$(script watch)" > /dev/null 2>&1 || echo "the watch stopped" >&2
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
touch "$SANDBOX/bot-down"
watch_times 2
alerts "two failures" 0
watch_times 1
alerts "the third failure" 1 "The bot does not answer: 3"
watch_times 5
alerts "an outage already told" 0
rm "$SANDBOX/bot-down"
watch_times 2
alerts "the return" 1 "The bot answers again"

touch "$SANDBOX/site-down"
watch_times 3
alerts "a public address that does not answer" 1 "The public address"
rm "$SANDBOX/site-down"
watch_times 1
alerts "the return of the public address" 1 "answers again"

touch "$SANDBOX/bot-down" "$SANDBOX/silent"
watch_times 5
alerts "an alert that cannot leave" 0
rm "$SANDBOX/silent"
watch_times 1
alerts "the alert leaves later" 1 "The bot does not answer: 6"
echo "2000 560" > "$STATE_DIRECTORY/bot"
watch_times 1
alerts "a reminder after a day" 1 "2001 checks"
: > "$STATE_DIRECTORY/bot"
rm "$SANDBOX/bot-down"
watch_times 1
alerts "an empty state is no return" 0

[ "$FAILED" -eq 0 ]
