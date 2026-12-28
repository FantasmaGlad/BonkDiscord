# shellcheck shell=bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad

REHEARSAL=${REHEARSAL:-120}

unpack() {
  rm -rf "${WORK:?}/tree" "${WORK:?}/scratch"
  dpkg-deb -x "$(package_file "$1")" "$WORK/tree" \
    && chmod 755 "$WORK" "$WORK/tree" \
    && install -d -m 1777 "$WORK/scratch" \
    && install -m 644 "$CONFIG" "$WORK/config.toml"
}

rehearses() {
  unpack "$1" || fail "version $1 is not unpacked"
  for _ in 1 2; do
    if timeout --kill-after=10 "$REHEARSAL" runuser -u nobody -- "$WORK/tree/usr/lib/bonk-discord/bonk-discord" check \
      --config "$WORK/config.toml" --tree "$WORK/tree" --scratch "$WORK/scratch"; then return 0; fi
    sleep 5
  done
  return 1
}
