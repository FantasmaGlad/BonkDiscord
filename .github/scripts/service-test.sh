#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

DEB=$(realpath "${1:?usage: service-test.sh <package>}")
ROOT=$(git rev-parse --show-toplevel)
EXAMPLE=d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a
UNIT=bonk-discord.service
UPDATER=bonk-discord-update.service
WATCH=bonk-discord-watch.service
KEPT=/var/cache/bonk-discord-update/tested.deb
PROGRAMS=/usr/lib/bonk-discord
VERSION=$(dpkg-deb -f "$DEB" Version)
WATCHDOG=75

fail() {
  echo "ERROR: $1" >&2
  sudo journalctl -u "$UNIT" --no-pager -o cat | tail -n 40 >&2
  exit 1
}

shows() {
  systemctl show "$UNIT" -P "$1"
}

encrypt() {
  echo "test" | sudo systemd-creds encrypt --with-key=host --name="$1" - "/etc/credstore.encrypted/bonk-discord.$1"
}

inside_updater() {
  printf '[Service]\nEnvironment=DEBIAN_FRONTEND=noninteractive NEEDRESTART_MODE=l\nExecStart=\nExecStart=%s\n' "$2" \
    | sudo install -D -m 644 /dev/stdin "/etc/systemd/system/$UPDATER.d/trial.conf"
  sudo systemctl daemon-reload
  if ! sudo systemctl start "$UPDATER"; then
    sudo journalctl -u "$UPDATER" --no-pager -o cat | tail -n 20 >&2
    fail "the updater cannot $1"
  fi
}

sudo apt-get install -y --no-install-recommends "$DEB"
sudo systemctl stop bonk-discord-update.timer bonk-discord-watch.timer
sed -e "s/^public_key = .*/public_key = \"$EXAMPLE\"/" -e 's/"0"/"1"/' "$ROOT/deploy/config.example.toml" \
  | sudo install -D -m 644 /dev/stdin /etc/bonk-discord/config.toml
sudo install -d -m 700 /etc/credstore.encrypted
encrypt discord-token
encrypt github-webhook
for unit in "$UNIT" "$WATCH"; do
  printf '[Service]\nIPAddressDeny=any\nIPAddressAllow=localhost\n' \
    | sudo install -D -m 644 /dev/stdin "/etc/systemd/system/$unit.d/offline.conf"
done
sudo systemctl daemon-reload

complaints=$(systemd-analyze verify /usr/lib/systemd/system/bonk-discord*.{service,timer} 2>&1 | grep bonk-discord || true)
[ -z "$complaints" ] || fail "the units are wrong: $complaints"
systemd-analyze security --threshold=30 "$UNIT" > /dev/null || fail "the service is less confined"
systemd-analyze security --threshold=30 "$WATCH" > /dev/null || fail "the watch is less confined"
systemd-analyze security --threshold=66 "$UPDATER" > /dev/null || fail "the updater is less confined"

inside_updater "rehearse a version" "/usr/sbin/runuser -u nobody -- $PROGRAMS/bonk-discord check --tree / --scratch /tmp"
sudo install -m 600 "$DEB" "$KEPT"
inside_updater "install a version" "/usr/bin/apt-get -q -y install --reinstall --no-install-recommends $KEPT"
encrypt alert-url
inside_updater "read the address of the alerts" "/usr/bin/test -s %d/alert-url"

sudo systemctl start "$UNIT" || fail "the service does not start without a network"
sleep "$WATCHDOG"
[ "$(shows ActiveState)" = active ] || fail "the service does not stay up"
[ "$(shows NRestarts)" = 0 ] || fail "the watchdog restarted the service"
[ "$(shows User)" = bonk-discord ] || fail "the service runs as $(shows User)"
answer=$(curl -s http://127.0.0.1:8787/ping)
[ "$(jq -r .version <<< "$answer")" = "$VERSION" ] || fail "unexpected answer: $answer"
[ "$(jq -r .status <<< "$answer")" = disconnected ] || fail "unexpected state: $answer"

sudo systemctl start "$WATCH" || fail "the watch does not run"
for seen in "settings 0 0" "bot 1 0"; do
  read -r name expected <<< "$seen"
  count=$(sudo cat "/var/lib/private/bonk-discord-watch/$name") || fail "the watch does not check the $name"
  [ "$count" = "$expected" ] || fail "the watch counts $count for the $name"
done

sudo apt-get purge -y bonk-discord
left=$(sudo find /etc /var -name 'bonk-discord*' ! -path '/etc/systemd/system/*' ! -path '/var/lib/systemd/*' ! -path '/var/log/*' 2> /dev/null || true)
[ -z "$left" ] || fail "the purge leaves $left"
