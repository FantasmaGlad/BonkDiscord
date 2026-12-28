# shellcheck shell=bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad

PATIENCE=${PATIENCE:-90}
PROOF=${PROOF:-30}

level() {
  local seen
  seen=$(curl -sS --max-time 5 "$PING" 2> /dev/null | jq -r --arg version "$1" \
    'if .version != $version then "mute" elif .status == "ok" then "ok" else "answers" end' 2> /dev/null) || seen=mute
  echo "${seen:-mute}"
}

reaches() {
  local seen
  seen=$(level "$1")
  [ "$seen" = ok ] || { [ "$seen" = answers ] && [ "$2" != ok ]; }
}

restarts() {
  systemctl show bonk-discord.service -P NRestarts || true
}

serves() {
  local end=$((SECONDS + PATIENCE)) before
  while [ "$SECONDS" -lt "$end" ]; do
    before=$(restarts)
    if reaches "$1" "$2"; then
      sleep "$PROOF"
      if reaches "$1" "$2" && [ "$(restarts)" = "$before" ]; then return 0; fi
    fi
    sleep 2
  done
  return 1
}
