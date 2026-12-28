# shellcheck shell=bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad

DEPLOY=$(realpath "${1:-$SCRIPTS/../../deploy}")
SANDBOX=$(mktemp -d)
trap 'rm -rf "$SANDBOX"' EXIT
export SANDBOX GNUPGHOME=$SANDBOX/gnupg BONK_DISCORD_ROOT=$SANDBOX/host APT_CONFIG=$SANDBOX/apt.conf
export LC_ALL=C.UTF-8 PATIENCE=1 LOCK_PATIENCE=1 REHEARSAL=20
export STATE_DIRECTORY=$SANDBOX/state CACHE_DIRECTORY=$SANDBOX/cache RUNTIME_DIRECTORY=$SANDBOX/run
export CREDENTIALS_DIRECTORY=$SANDBOX/credentials
HOST=$BONK_DISCORD_ROOT
ARCH=$(dpkg --print-architecture)
FAILED=0
mkdir -m 700 "$GNUPGHOME"
mkdir -p "$SANDBOX/bin" "$SANDBOX/releases"
"$SCRIPTS/deployed.sh" "$DEPLOY" update > "$SANDBOX/update"

new_key() {
  gpg --batch --quiet --pinentry-mode loopback --passphrase '' --quick-gen-key "$1" ed25519 sign never
}

stub() {
  { printf '%s\n' '#!/usr/bin/env bash'; cat; } > "$SANDBOX/bin/$1"
  chmod 755 "$SANDBOX/bin/$1"
}

cat > "$APT_CONFIG" << APT
Dir "$HOST";
Dir::State::status "$HOST/var/lib/dpkg/status";
Dir::Bin::dpkg "$SANDBOX/bin/dpkg";
Dir::Cache::pkgcache "";
Dir::Cache::srcpkgcache "";
Debug::NoLocking "true";
DPkg::Use-Pty "0";
APT

stub cut-at << 'STUB'
if [ "$(cat "$SANDBOX/cut" 2> /dev/null)" = "$*" ]; then
  rm "$SANDBOX/cut"
  kill -9 -- "-$(ps -o pgid= $$ | tr -d ' ')"
fi
STUB
stub dpkg << 'STUB'
run() {
  /usr/bin/dpkg --root="$BONK_DISCORD_ROOT" --force-not-root --force-script-chrootless --log=/dev/null "$@"
}
case " $* " in
  *" --install "* | *" --configure "* | *" --unpack "*)
    if [ -f "$SANDBOX/locked" ]; then echo "dpkg: error: dpkg frontend lock was locked by another process" >&2; exit 2; fi ;;
  *) run "$@"; exit ;;
esac
if [[ " $* " == *" --configure "* ]]; then
  "$SANDBOX/bin/cut-at" configure
  if [ -f "$SANDBOX/broken" ]; then rm "$SANDBOX/broken"; exit 1; fi
  if [ -f "$SANDBOX/lock-later" ]; then mv "$SANDBOX/lock-later" "$SANDBOX/locked"; fi
fi
run "$@" || exit
if [[ " $* " == *" --install "* ]]; then "$SANDBOX/bin/cut-at" installed; fi
STUB
stub dpkg-query << 'STUB'
exec /usr/bin/dpkg-query --admindir="$BONK_DISCORD_ROOT/var/lib/dpkg" "$@"
STUB
stub apt-get << 'STUB'
if [ -f "$SANDBOX/locked" ]; then echo "E: Could not get lock" >&2; exit 100; fi
if ls "$BONK_DISCORD_ROOT/var/lib/dpkg/updates" | grep -qE '^[0-9]+$'; then
  echo "E: dpkg was interrupted, you must manually run 'dpkg --configure -a' to correct the problem." >&2
  exit 100
fi
exec /usr/bin/apt-get "$@"
STUB
stub runuser << 'STUB'
exec "${@:4}"
STUB
stub sleep << 'STUB'
exec /usr/bin/sleep 0.2
STUB
stub systemctl << 'STUB'
[ "$*" = "show bonk-discord.service -P NRestarts" ] || exit 1
if [ ! -f "$BONK_DISCORD_ROOT/usr/lib/bonk-discord/restless" ]; then echo 0; exit; fi
echo . >> "$SANDBOX/restarts"
wc -l < "$SANDBOX/restarts"
STUB
stub curl << 'STUB'
out=/dev/stdout
while [ $# -gt 1 ]; do
  case $1 in
    -o) out=$2 ;;
    --data-binary)
      [ ! -f "$SANDBOX/silent" ] || exit 6
      cat >> "$SANDBOX/alerts"
      exit 0 ;;
  esac
  shift
done
case $1 in
  http://127.0.0.1:9999/ping)
    answers=$BONK_DISCORD_ROOT/usr/lib/bonk-discord/ping
    asked=$SANDBOX/asked-$(cksum < "$answers" | tr ' ' -)
    echo . >> "$asked"
    awk -v n="$(wc -l < "$asked")" 'NR <= n { line = $0 } END { print line }' "$answers" ;;
  https://api.github.com/*)
    [ ! -f "$SANDBOX/offline" ] || exit 6
    cat "$SANDBOX/releases/${1##*/releases/}" > "$out" ;;
  https://files.invalid/*) cat "$SANDBOX/releases/${1#https://files.invalid/}" > "$out" ;;
  *) echo "unexpected address: $1" >&2; exit 6 ;;
esac
STUB

program() {
  echo '#!/bin/sh'
  cat << PROGRAM
case \$1 in
  addresses)
    [ ! -f "\$SANDBOX/no-address" ] || exit 1
    printf 'local http://127.0.0.1:9999/ping\npublic https://site.invalid/ping\n' ;;
  check)
    [ "\$2 \$4 \$6" = "--config --tree --scratch" ] && [ -f "\$3" ] && [ -d "\$5/usr/share/bonk-discord" ] || exit 1
    echo captured > "\$7/captures" || exit 1
    [ ! -f "\$SANDBOX/sick" ] || exit 1
    $1 ;;
esac
PROGRAM
}

package() {
  local version=$1 check=$2 ping=$3 tree=$SANDBOX/tree script
  rm -rf "$tree"
  mkdir -p "$tree/DEBIAN" "$tree/usr/lib/bonk-discord" "$tree/usr/share/bonk-discord"
  printf 'Package: bonk-discord\nVersion: %s\nArchitecture: %s\nMaintainer: test <test@example.invalid>\nDescription: test\n' \
    "$version" "$ARCH" > "$tree/DEBIAN/control"
  for script in preinst postinst postrm; do
    printf '#!/bin/sh\n"%s/bin/cut-at" %s %s\n' "$SANDBOX" "$script" "$version" > "$tree/DEBIAN/$script"
  done
  program "$check" > "$tree/usr/lib/bonk-discord/bonk-discord"
  printf '%s\n' "$ping" > "$tree/usr/lib/bonk-discord/ping"
  cp "${UPDATER:-$SANDBOX/update}" "$tree/usr/lib/bonk-discord/update"
  if [ -n "${RESTLESS:-}" ]; then touch "$tree/usr/lib/bonk-discord/restless"; fi
  chmod 755 "$tree/DEBIAN"/p* "$tree/usr/lib/bonk-discord"/{bonk-discord,update}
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
  local ping=${1-'{"version":"1.0.0"}'}
  rm -rf "$HOST" "$STATE_DIRECTORY" "$CACHE_DIRECTORY" "$RUNTIME_DIRECTORY" "$CREDENTIALS_DIRECTORY" "$SANDBOX/releases"/* \
    "$SANDBOX"/{alerts,asked-*,locked,lock-later,offline,silent,sick,no-address,cut,broken,restarts}
  mkdir -p "$HOST"/{etc/{bonk-discord,apt/{apt.conf.d,sources.list.d,preferences.d}},usr/share/bonk-discord,var/lib/dpkg/{info,updates},var/lib/apt/lists/partial} \
    "$HOST"/var/{cache/apt/archives/partial,log/apt} \
    "$STATE_DIRECTORY" "$CACHE_DIRECTORY" "$RUNTIME_DIRECTORY" "$CREDENTIALS_DIRECTORY"
  touch "$HOST/var/lib/dpkg/status" "$SANDBOX/alerts"
  echo "https://alerts.invalid" > "$CREDENTIALS_DIRECTORY/alert-url"
  echo 'listen = "127.0.0.1:9999"' > "$HOST/etc/bonk-discord/config.toml"
  gpg --batch --yes --export release@example.invalid > "$HOST/usr/share/bonk-discord/release-key.gpg"
  package 1.0.0 "exit 0" "$ping"
  release 1.0.0 release@example.invalid
  PATH=$SANDBOX/bin:$PATH dpkg --install "$SANDBOX/releases/bonk-discord_1.0.0_$ARCH.deb" > /dev/null
}

offers() {
  package 1.1.0 "$1" "$2"
  release 1.1.0 release@example.invalid
}

update() {
  PATH=$SANDBOX/bin:$PATH setsid --wait "$HOST/usr/lib/bonk-discord/update" > "$SANDBOX/log" 2>&1
}

updates() {
  local n
  for ((n = 0; n < $1; n++)); do update || true; done
}

state() {
  /usr/bin/dpkg-query --admindir="$HOST/var/lib/dpkg" -W -f '${db:Status-Status} ${Version}' "${1:-bonk-discord}"
}

expect() {
  local name=$1 version=$2 code=$3 said=$4 code_found=0
  update || code_found=$?
  if [ "$(state)" = "installed $version" ] && [ "$code_found" -eq "$code" ] && grep -qF "$said" "$SANDBOX/log"; then
    echo "OK $name"
  else
    echo "ERROR $name: $(state), code $code_found, expected version $version, code $code, \"$said\"" >&2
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

is() {
  [ "$(state "${@:2}")" = "$1" ]
}

refused_nothing() {
  nothing_in "$STATE_DIRECTORY/refused"
}

alerts() {
  [ "$(grep -c "$2" "$SANDBOX/alerts" || true)" -eq "$1" ]
}

new_key release@example.invalid
new_key other@example.invalid
