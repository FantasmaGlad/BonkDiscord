#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

DEPLOY=$(realpath "${1:-$(dirname "$0")/../../deploy}")
SANDBOX=$(mktemp -d)
trap 'rm -rf "$SANDBOX"' EXIT
export SANDBOX GNUPGHOME=$SANDBOX/gnupg PATIENCE=2 BONK_DISCORD_ROOT=$SANDBOX/host
export STATE_DIRECTORY=$SANDBOX/state CACHE_DIRECTORY=$SANDBOX/cache CREDENTIALS_DIRECTORY=$SANDBOX/credentials
HOST=$BONK_DISCORD_ROOT
ARCH=$(dpkg --print-architecture)
FAILED=0
mkdir -m 700 "$GNUPGHOME"
mkdir -p "$SANDBOX/bin" "$SANDBOX/releases"

script() {
  if [ -f "$DEPLOY/$1.sh" ]; then echo "$DEPLOY/$1.sh"; else echo "$DEPLOY/$1"; fi
}

new_key() {
  gpg --batch --quiet --pinentry-mode loopback --passphrase '' --quick-gen-key "$1" ed25519 sign never
}

stub() {
  { printf '%s\n' '#!/usr/bin/env bash'; cat; } > "$SANDBOX/bin/$1"
  chmod 755 "$SANDBOX/bin/$1"
}

stub dpkg << 'STUB'
exec /usr/bin/dpkg --root="$BONK_DISCORD_ROOT" --force-not-root --force-script-chrootless --log=/dev/null "$@"
STUB
stub dpkg-query << 'STUB'
exec /usr/bin/dpkg-query --admindir="$BONK_DISCORD_ROOT/var/lib/dpkg" "$@"
STUB
stub apt-get << 'STUB'
if [ -f "$SANDBOX/locked" ]; then echo "E: Could not get lock" >&2; exit 100; fi
if [ -f "$SANDBOX/cut" ]; then
  rm "$SANDBOX/cut"
  dpkg --unpack "${!#}" > /dev/null
  kill -9 "$PPID"
  exit 1
fi
if [ -f "$SANDBOX/broken" ]; then
  rm "$SANDBOX/broken"
  dpkg --unpack "${!#}" > /dev/null
  exit 100
fi
exec dpkg --force-downgrade --install "${!#}"
STUB
stub runuser << 'STUB'
exec "${@:4}"
STUB
stub sleep << 'STUB'
exec /usr/bin/sleep 0.2
STUB
stub curl << 'STUB'
out=/dev/stdout
while [ $# -gt 1 ]; do
  case $1 in -o) out=$2 ;; --data-binary) cat >> "$SANDBOX/alerts" ; exit 0 ;; esac
  shift
done
case $1 in
  http://127.0.0.1:9999/ping) cat "$BONK_DISCORD_ROOT/usr/lib/bonk-discord/ping" ;;
  https://api.github.com/*)
    [ ! -f "$SANDBOX/offline" ] || exit 6
    cat "$SANDBOX/releases/${1##*/releases/}" > "$out" ;;
  https://files.invalid/*) cat "$SANDBOX/releases/${1#https://files.invalid/}" > "$out" ;;
  *) echo "unexpected address: $1" >&2; exit 6 ;;
esac
STUB

package() {
  local version=$1 check=$2 ping=$3 tree=$SANDBOX/tree
  rm -rf "$tree"
  mkdir -p "$tree/DEBIAN" "$tree/usr/lib/bonk-discord" "$tree/usr/share/bonk-discord"
  printf 'Package: bonk-discord\nVersion: %s\nArchitecture: %s\nMaintainer: test <test@example.invalid>\nDescription: test\n' \
    "$version" "$ARCH" > "$tree/DEBIAN/control"
  printf '#!/bin/sh\nexit %s\n' "$check" > "$tree/usr/lib/bonk-discord/bonk-discord"
  chmod 755 "$tree/usr/lib/bonk-discord/bonk-discord"
  printf '%s\n' "$ping" > "$tree/usr/lib/bonk-discord/ping"
  dpkg-deb --root-owner-group --build "$tree" "$SANDBOX/releases/bonk-discord_${version}_$ARCH.deb" > /dev/null
}

release() {
  local version=$1 key=$2 folder=$SANDBOX/releases
  local deb=bonk-discord_${version}_$ARCH.deb
  mkdir -p "$folder/tags" "$folder/$version"
  (cd "$folder" && sha256sum "$deb") > "$folder/$version/SHA256SUMS"
  gpg --batch --yes --quiet --local-user "$key" --armor --detach-sign "$folder/$version/SHA256SUMS"
  jq -n --arg v "$version" --arg deb "$deb" '{tag_name: ("v" + $v), assets: [
    {name: "SHA256SUMS", browser_download_url: ("https://files.invalid/" + $v + "/SHA256SUMS")},
    {name: "SHA256SUMS.asc", browser_download_url: ("https://files.invalid/" + $v + "/SHA256SUMS.asc")},
    {name: $deb, browser_download_url: ("https://files.invalid/" + $deb)}]}' > "$folder/tags/v$version"
  cp "$folder/tags/v$version" "$folder/latest"
}

host() {
  rm -rf "$HOST" "$STATE_DIRECTORY" "$CACHE_DIRECTORY" "$SANDBOX"/{alerts,locked,offline,cut,broken} "$SANDBOX/releases"/*
  mkdir -p "$HOST"/{etc/bonk-discord,usr/lib/bonk-discord,usr/share/bonk-discord,var/lib/dpkg/{info,updates}} \
    "$STATE_DIRECTORY" "$CACHE_DIRECTORY" "$CREDENTIALS_DIRECTORY"
  touch "$HOST/var/lib/dpkg/status" "$SANDBOX/alerts"
  echo "https://alerts.invalid" > "$CREDENTIALS_DIRECTORY/alert-url"
  printf 'listen = "127.0.0.1:9999"\n\n[paths]\nprograms = "/none"\n\n[discord]\nsite = "https://site.invalid"\n' \
    > "$HOST/etc/bonk-discord/config.toml"
  cp "$(script common)" "$HOST/usr/lib/bonk-discord/common.sh"
  gpg --batch --yes --export release@example.invalid > "$HOST/usr/share/bonk-discord/release-key.gpg"
  package 1.0.0 0 '{"version":"1.0.0"}'
  release 1.0.0 release@example.invalid
  PATH=$SANDBOX/bin:$PATH dpkg --install "$SANDBOX/releases/bonk-discord_1.0.0_$ARCH.deb" > /dev/null
}

update() {
  PATH=$SANDBOX/bin:$PATH bash "$(script update)" > "$SANDBOX/log" 2>&1
}

expect() {
  local name=$1 version=$2 code=$3 said=$4 state code_found=0
  update || code_found=$?
  state=$(/usr/bin/dpkg-query --admindir="$HOST/var/lib/dpkg" -W -f '${db:Status-Status} ${Version}' bonk-discord)
  if [ "$state" = "installed $version" ] && [ "$code_found" -eq "$code" ] && grep -qF "$said" "$SANDBOX/log"; then
    echo "OK $name"
  else
    echo "ERROR $name: $state, code $code_found, expected version $version, code $code, \"$said\"" >&2
    cat "$SANDBOX/log" >&2
    FAILED=$((FAILED + 1))
  fi
}

holds() {
  local name=$1
  shift
  if "$@"; then echo "OK $name"; else echo "ERROR $name" >&2; FAILED=$((FAILED + 1)); fi
}

nothing_in() {
  [ ! -s "$1" ]
}

is_unpacked() {
  [ "$(/usr/bin/dpkg-query --admindir="$HOST/var/lib/dpkg" -W -f '${db:Status-Status}' bonk-discord)" = unpacked ]
}

new_key release@example.invalid
new_key other@example.invalid

host
expect "nothing newer" 1.0.0 0 "is the latest"
package 1.1.0 0 '{"status":"disconnected","version":"1.1.0"}'
release 1.1.0 release@example.invalid
expect "a newer release, while discord is down" 1.1.0 0 "version 1.1.0 is installed"
holds "the previous package is kept" test -f "$CACHE_DIRECTORY/bonk-discord_1.0.0_$ARCH.deb"

host
package 1.1.0 0 '{"version":"1.1.0"}'
release 1.1.0 other@example.invalid
expect "a signature by another key" 1.0.0 1 "signature of its hashes is wrong"
holds "a wrong signature refuses nothing for good" nothing_in "$STATE_DIRECTORY/refused"
release 1.1.0 release@example.invalid
package 1.1.0 0 '{"version":"other"}'
expect "a package that is not the signed one" 1.0.0 1 "its hash is wrong"

host
package 1.1.0 1 '{"version":"1.1.0"}'
release 1.1.0 release@example.invalid
expect "a rehearsal that fails" 1.0.0 0 "its rehearsal fails"
expect "a refused version" 1.0.0 0 "was refused before"

host
package 1.1.0 0 ''
release 1.1.0 release@example.invalid
expect "a version that does not answer" 1.0.0 0 "Version 1.0.0 is back"
holds "the return is reported" grep -q "1.1.0 is refused" "$SANDBOX/alerts"

host
package 1.1.0 0 '{"version":"1.1.0"}'
release 1.1.0 release@example.invalid
touch "$SANDBOX/locked"
expect "a lock held by another installation" 1.0.0 1 "is untouched"
rm "$SANDBOX/locked"
expect "the lock released" 1.1.0 0 "version 1.1.0 is installed"

host
package 1.1.0 0 '{"version":"1.1.0"}'
release 1.1.0 release@example.invalid
touch "$SANDBOX/cut"
update || true
holds "a cut leaves the package unpacked" is_unpacked
expect "the run after a cut" 1.1.0 0 "version 1.1.0 is installed"

host
package 1.1.0 0 ''
release 1.1.0 release@example.invalid
touch "$SANDBOX/cut"
update || true
expect "the run after a cut on a mute version" 1.0.0 0 "Version 1.0.0 is back"

host
package 1.1.0 0 '{"version":"1.1.0"}'
release 1.1.0 release@example.invalid
touch "$SANDBOX/broken"
expect "an installation that stops halfway" 1.0.0 0 "Version 1.0.0 is back"

host
touch "$SANDBOX/offline"
for _ in 1 2 3 4 5 6 7; do update || true; done
holds "seven failures are not reported" nothing_in "$SANDBOX/alerts"
update || true
holds "the eighth failure in a row is reported" grep -q "Updates fail: 8" "$SANDBOX/alerts"
rm "$SANDBOX/offline"
expect "the network back" 1.0.0 0 "is the latest"
holds "a success clears the count" grep -qx 0 "$STATE_DIRECTORY/trouble"

[ "$FAILED" -eq 0 ]
