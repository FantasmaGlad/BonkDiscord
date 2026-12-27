#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

. "${BONK_DISCORD_ROOT:-}/usr/lib/bonk-discord/common.sh"

PACKAGE=bonk-discord
API=https://api.github.com/repos/FantasmaGlad/BonkDiscord/releases
KEYRING=$ROOT/usr/share/$PACKAGE/release-key.gpg
PENDING=$STATE_DIRECTORY/pending
REFUSED=$STATE_DIRECTORY/refused
TROUBLE=$STATE_DIRECTORY/trouble
FIRST_REPORT=8
REMINDER=96
PATIENCE=${PATIENCE:-90}
ARCH=$(dpkg --print-architecture)
WORK=$(mktemp -d)

finish() {
  local code=$? count=0
  rm -rf "$WORK"
  if [ "$code" -eq 0 ]; then
    keep "$TROUBLE" 0
    return
  fi
  if [ -f "$TROUBLE" ]; then count=$(< "$TROUBLE"); fi
  [[ $count =~ ^[0-9]+$ ]] || count=0
  count=$((count + 1))
  keep "$TROUBLE" "$count"
  if [ "$count" -eq "$FIRST_REPORT" ] || [ $((count % REMINDER)) -eq 0 ]; then
    alert "Updates fail: $count attempts in a row. The installed version stays." || true
  fi
}
trap finish EXIT

fail() {
  echo "$1" >&2
  exit 1
}

package_state() {
  dpkg-query -W -f '${db:Status-Status} ${Version}' "$PACKAGE" 2> /dev/null || true
}

package_file() {
  echo "$CACHE_DIRECTORY/${PACKAGE}_$1_$ARCH.deb"
}

serves() {
  local end=$((SECONDS + PATIENCE)) ping
  ping=$(local_ping)
  while [ "$SECONDS" -lt "$end" ]; do
    if [ "$(curl -sS --max-time 5 "$ping" 2> /dev/null | jq -r .version 2> /dev/null)" = "$1" ]; then return 0; fi
    sleep 2
  done
  return 1
}

install_package() {
  DEBIAN_FRONTEND=noninteractive NEEDRESTART_MODE=l apt-get -q -y -o DPkg::Lock::Timeout=600 \
    install --no-install-recommends --allow-downgrades "$1"
}

refuse() {
  grep -qxF "$1" "$REFUSED" 2> /dev/null || echo "$1" >> "$REFUSED"
  rm -f "$PENDING"
  alert "Version $1 is refused: $2" || true
}

fetch() {
  local version=$1 folder=$WORK/$1 deb name url
  deb=${PACKAGE}_${version}_$ARCH.deb
  mkdir -p "$folder"
  curl -fsSL --retry 3 --max-time 60 -o "$folder/release.json" "$API/tags/v$version"
  for name in SHA256SUMS SHA256SUMS.asc "$deb"; do
    url=$(jq -er --arg name "$name" '.assets[] | select(.name == $name) | .browser_download_url' "$folder/release.json")
    curl -fsSL --retry 3 --max-time 300 -o "$folder/$name" "$url"
  done
  gpgv --quiet --keyring "$KEYRING" "$folder/SHA256SUMS.asc" "$folder/SHA256SUMS" \
    || fail "version $version: the signature of its hashes is wrong"
  grep -F "  $deb" "$folder/SHA256SUMS" > "$folder/expected" || fail "version $version: its hash is not published"
  (cd "$folder" && sha256sum --check --strict --quiet expected) || fail "version $version: its hash is wrong"
  install -m 600 "$folder/$deb" "$(package_file "$version").part"
  mv "$(package_file "$version").part" "$(package_file "$version")"
}

unpack() {
  local tree=$WORK/tree
  dpkg-deb -x "$(package_file "$1")" "$tree"
  chmod 755 "$WORK" "$tree"
  {
    awk '/^\[/ { skip = ($0 == "[paths]") } !skip' "$CONFIG"
    printf '\n[paths]\nprograms = "%s"\ndata = "%s"\nstate = "/tmp"\nruntime = "/tmp"\n' \
      "$tree/usr/lib/$PACKAGE" "$tree/usr/share/$PACKAGE"
  } > "$WORK/config.toml"
  chmod 644 "$WORK/config.toml"
}

rehearses() {
  local program=$WORK/tree/usr/lib/$PACKAGE/$PACKAGE
  for _ in 1 2; do
    if runuser -u nobody -- "$program" check --config "$WORK/config.toml"; then return 0; fi
    sleep 5
  done
  return 1
}

conclude() {
  local version=$1 previous=$2
  if [ "$(package_state)" = "installed $version" ] && serves "$version"; then
    find "$CACHE_DIRECTORY" -name '*.deb*' ! -path "$(package_file "$version")" ! -path "$(package_file "$previous")" -delete
    rm -f "$PENDING"
    echo "version $version is installed"
    return
  fi
  if install_package "$(package_file "$previous")" && serves "$previous"; then
    refuse "$version" "it does not answer. Version $previous is back."
    return
  fi
  refuse "$version" "it does not answer, and version $previous is not back: the service needs attention."
  exit 1
}

settle() {
  local version previous
  [ -f "$PENDING" ] || return 0
  read -r version previous < "$PENDING"
  echo "an installation of version $version was cut"
  dpkg --configure -a || true
  if [ "$(package_state)" = "installed $previous" ]; then
    rm -f "$PENDING"
    return
  fi
  conclude "$version" "$previous"
}

settle
read -r state installed <<< "$(package_state)"
[ "$state" = installed ] || fail "the package is in the state ${state:-absent}"
curl -fsSL --retry 3 --max-time 60 -o "$WORK/latest.json" "$API/latest"
version=$(jq -er '.tag_name | ltrimstr("v")' "$WORK/latest.json")
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "unexpected version: $version"
if ! dpkg --compare-versions "$version" gt "$installed"; then
  echo "version $installed is the latest"
  exit 0
fi
if grep -qxF "$version" "$REFUSED" 2> /dev/null; then
  echo "version $version was refused before"
  exit 0
fi
fetch "$version"
unpack "$version"
if ! rehearses; then
  refuse "$version" "its rehearsal fails. Version $installed stays."
  exit 0
fi
[ -f "$(package_file "$installed")" ] || fetch "$installed"
keep "$PENDING" "$version $installed"
sync -f "$PENDING"
if ! install_package "$(package_file "$version")" && [ "$(package_state)" = "installed $installed" ]; then
  rm -f "$PENDING"
  fail "version $version is not installed, and version $installed is untouched"
fi
conclude "$version" "$installed"
