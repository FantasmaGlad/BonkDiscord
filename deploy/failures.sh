# shellcheck shell=bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad

streak() {
  local count told
  read -r count told <<< "$(recall "$1")"
  [[ $count =~ ^[0-9]+$ ]] || count=0
  [[ $told =~ ^[0-9]+$ ]] || told=0
  echo "$count $told"
}

lengthen() {
  local count told
  read -r count told <<< "$(streak "$1")"
  remember "$1" "$((count + 1)) $told" || true
}

report() {
  local name=$1 first=$2 reminder=$3 message=$4 count told
  read -r count told <<< "$(streak "$name")"
  if [ "$count" -lt "$first" ] || { [ "$told" -ne 0 ] && [ $((count - told)) -lt "$reminder" ]; }; then return 0; fi
  if alert "${message/COUNT/$count}"; then remember "$name" "$count $count" || true; fi
}
