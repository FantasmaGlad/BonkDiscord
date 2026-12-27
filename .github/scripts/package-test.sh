#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

DEB=$(realpath "${1:?usage: package-test.sh <package>}")
ROOT=$(git rev-parse --show-toplevel)
EXAMPLE=d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a
FINGERPRINT=9AF575B75AC36082D9AFACB2829E272862B168CF
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

dpkg-deb -x "$DEB" "$WORK/root"
mkdir "$WORK/state" "$WORK/run"
{
  sed -e "s/^public_key = .*/public_key = \"$EXAMPLE\"/" -e 's/"0"/"1"/' "$ROOT/deploy/config.example.toml"
  printf '\n[paths]\nprograms = "%s"\ndata = "%s"\nstate = "%s"\nruntime = "%s"\n' \
    "$WORK/root/usr/lib/bonk-discord" "$WORK/root/usr/share/bonk-discord" "$WORK/state" "$WORK/run"
} > "$WORK/config.toml"
"$WORK/root/usr/lib/bonk-discord/bonk-discord" check --config "$WORK/config.toml"

keys=$(gpg --batch --with-colons --show-keys "$WORK/root/usr/share/bonk-discord/release-key.gpg" \
  | awk -F: '$1 == "pub" { primary = 1 } $1 == "fpr" && primary { print $10; primary = 0 }')
[ "$keys" = "$FINGERPRINT" ] || { echo "the keyring holds ${keys:-no key}" >&2; exit 1; }
"$ROOT/.github/scripts/update-test.sh" "$WORK/root/usr/lib/bonk-discord"
"$ROOT/.github/scripts/watch-test.sh" "$WORK/root/usr/lib/bonk-discord"
grep -q 'libc6' <<< "$(dpkg-deb -f "$DEB" Depends)" || { echo "libc6 is not a dependency" >&2; exit 1; }
lintian --fail-on error,warning "$DEB"

if dpkg-deb --contents "$DEB" | grep -vE ' (root/root|0/0) '; then
  echo "a file does not belong to root" >&2
  exit 1
fi

dpkg-deb --control "$DEB" "$WORK/control"
for unit in bonk-discord.service bonk-discord-update.timer bonk-discord-watch.timer; do
  grep -q "deb-systemd-helper enable .*$unit" "$WORK/control/postinst" || { echo "$unit is not enabled" >&2; exit 1; }
done
if grep -E 'deb-systemd-invoke .*(update|watch)' "$WORK/control/postinst" \
  || [ "$(grep -c 'deb-systemd-invoke stop' "$WORK/control/prerm")" != "$(grep -c ' = remove ' "$WORK/control/prerm")" ]; then
  echo "an upgrade would stop its own updater" >&2
  exit 1
fi
