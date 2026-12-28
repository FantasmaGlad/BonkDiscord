# shellcheck shell=bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad

ROOT=${BONK_DISCORD_ROOT:-}
CONFIG=$ROOT/etc/bonk-discord/config.toml

addresses() {
  "$ROOT/usr/lib/bonk-discord/bonk-discord" addresses --config "$CONFIG"
}

address() {
  awk -v name="$1" '$1 == name { print $2 }' <<< "$2"
}
