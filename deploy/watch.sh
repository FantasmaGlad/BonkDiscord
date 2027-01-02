# shellcheck shell=bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad

FAILURES=3
REMINDER=1440

passes() {
  local told
  read -r _ told <<< "$(streak "$1")"
  if [ "$told" -eq 0 ] || alert "$2"; then remember "$1" "0 0" || true; fi
}

fails() {
  lengthen "$1"
  report "$1" "$FAILURES" "$REMINDER" "$2: COUNT checks in a row failed."
}

probe() {
  local code
  code=$(curl -sS --max-time 10 -o /dev/null -w '%{http_code}' "$2") || code=
  if [ "$code" = 200 ]; then passes "$1" "$3 answers again."; else fails "$1" "$3 does not answer"; fi
}

if found=$(addresses); then
  passes settings "The configuration of the bot is read again."
  probe bot "$(address local "$found")" "The bot"
  probe site "$(address public "$found")" "The public address of the bot"
else
  fails settings "The configuration of the bot is not read"
fi
