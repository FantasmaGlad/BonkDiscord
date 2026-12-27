#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

. /usr/lib/bonk-discord/alert.sh

PACKAGE=bonk-discord
API=https://api.github.com/repos/FantasmaGlad/BonkDiscord
KEYRING=/usr/share/$PACKAGE/release-key.gpg
PING=http://127.0.0.1:8787/ping
PATIENCE=90
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

github() {
  curl -fsSL --retry 3 --max-time 300 -K <(printf 'header = "Authorization: Bearer %s"\n' "$(< "$CREDENTIALS_DIRECTORY/github-token")") "$@"
}

asset() {
  local url
  url=$(jq -er --arg name "$1" '.assets[] | select(.name == $name) | .url' "$WORK/release.json")
  github -H 'Accept: application/octet-stream' -o "$WORK/$1" "$url"
}

refuse() {
  echo "$VERSION" >> "$STATE_DIRECTORY/refused"
  alert "Version $VERSION is not installed: $1. Version $INSTALLED stays."
  exit 1
}

serves() {
  local end=$((SECONDS + PATIENCE))
  while [ "$SECONDS" -lt "$end" ]; do
    if [ "$(curl -fsS --max-time 5 "$PING" 2> /dev/null | jq -r .version)" = "$1" ]; then return 0; fi
    sleep 2
  done
  return 1
}

rehearse() {
  local root=$WORK/root
  dpkg-deb -x "$WORK/$DEB" "$root"
  chmod 755 "$WORK" "$root"
  {
    grep -v '^\[paths\]' /etc/$PACKAGE/config.toml
    printf '\n[paths]\nprograms = "%s"\ndata = "%s"\nstate = "/tmp"\nruntime = "/tmp"\n' \
      "$root/usr/lib/$PACKAGE" "$root/usr/share/$PACKAGE"
  } > "$WORK/config.toml"
  chmod 644 "$WORK/config.toml"
  runuser -u nobody -- "$root/usr/lib/$PACKAGE/$PACKAGE" check --config "$WORK/config.toml"
}

INSTALLED=$(dpkg-query -W -f '${Version}' $PACKAGE)
github -o "$WORK/release.json" "$API/releases/latest"
VERSION=$(jq -er '.tag_name | ltrimstr("v")' "$WORK/release.json")
[[ $VERSION =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "unexpected version: $VERSION" >&2; exit 1; }
if ! dpkg --compare-versions "$VERSION" gt "$INSTALLED"; then
  echo "version $INSTALLED is the latest"
  exit 0
fi
if grep -qxF "$VERSION" "$STATE_DIRECTORY/refused" 2> /dev/null; then
  echo "version $VERSION was refused before"
  exit 0
fi

ARCH=$(dpkg --print-architecture)
DEB=${PACKAGE}_${VERSION}_$ARCH.deb
for name in SHA256SUMS SHA256SUMS.asc "$DEB"; do asset "$name"; done
gpgv --quiet --keyring "$KEYRING" "$WORK/SHA256SUMS.asc" "$WORK/SHA256SUMS" || refuse "its signature is wrong"
grep -F "  $DEB" "$WORK/SHA256SUMS" > "$WORK/expected" || refuse "its hash is not published"
(cd "$WORK" && sha256sum --check --strict expected) || refuse "its hash is wrong"
rehearse || refuse "its rehearsal fails"

install -m 600 "$WORK/$DEB" "$CACHE_DIRECTORY/$DEB"
PREVIOUS=$CACHE_DIRECTORY/${PACKAGE}_${INSTALLED}_$ARCH.deb
if dpkg --install "$CACHE_DIRECTORY/$DEB" && serves "$VERSION"; then
  find "$CACHE_DIRECTORY" -name '*.deb' ! -path "$PREVIOUS" ! -name "$DEB" -delete
  echo "version $VERSION is installed"
  exit 0
fi
if [ -f "$PREVIOUS" ] && dpkg --install --force-downgrade "$PREVIOUS" && serves "$INSTALLED"; then
  refuse "it does not answer"
fi
echo "$VERSION" >> "$STATE_DIRECTORY/refused"
alert "Version $VERSION does not answer, and version $INSTALLED is not back: the service needs attention."
exit 1
