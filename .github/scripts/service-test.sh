#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

DEB=$(realpath "${1:?usage: service-test.sh <package>}")
ROOT=$(git rev-parse --show-toplevel)
EXAMPLE=d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a
UNIT=bonk-discord.service
UPDATER=bonk-discord-update.service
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

sudo apt-get install -y --no-install-recommends "$DEB"
sudo systemctl stop bonk-discord-update.timer bonk-discord-watch.timer
sed -e "s/^public_key = .*/public_key = \"$EXAMPLE\"/" -e 's/"0"/"1"/' "$ROOT/deploy/config.example.toml" \
  | sudo install -D -m 644 /dev/stdin /etc/bonk-discord/config.toml
sudo install -d -m 700 /etc/credstore.encrypted
for name in discord-token github-webhook alert-url; do
  echo "test" | sudo systemd-creds encrypt --with-key=host --name="$name" - "/etc/credstore.encrypted/bonk-discord.$name"
done
printf '[Service]\nIPAddressDeny=any\nIPAddressAllow=localhost\n' \
  | sudo install -D -m 644 /dev/stdin "/etc/systemd/system/$UNIT.d/offline.conf"
{
  cat /etc/bonk-discord/config.toml
  printf '\n[paths]\nprograms = "%s"\ndata = "/usr/share/bonk-discord"\nstate = "/tmp"\nruntime = "/tmp"\n' "$PROGRAMS"
} | sudo install -m 644 /dev/stdin /etc/bonk-discord/rehearsal.toml
printf '[Service]\nExecStart=\nExecStart=/usr/sbin/runuser -u nobody -- %s/bonk-discord check --config /etc/bonk-discord/rehearsal.toml\n' "$PROGRAMS" \
  | sudo install -D -m 644 /dev/stdin "/etc/systemd/system/$UPDATER.d/rehearsal.conf"
sudo systemctl daemon-reload

complaints=$(systemd-analyze verify /usr/lib/systemd/system/bonk-discord*.{service,timer} 2>&1 | grep bonk-discord || true)
[ -z "$complaints" ] || fail "the units are wrong: $complaints"
systemd-analyze security --threshold=30 "$UNIT" > /dev/null || fail "the service is less confined"
systemd-analyze security --threshold=30 bonk-discord-watch.service > /dev/null || fail "the watch is less confined"
systemd-analyze security --threshold=66 bonk-discord-update.service > /dev/null || fail "the updater is less confined"

sudo systemctl start "$UPDATER" || { sudo journalctl -u "$UPDATER" --no-pager -o cat | tail -n 20 >&2; fail "the updater cannot rehearse a version"; }
sudo rm "/etc/systemd/system/$UPDATER.d/rehearsal.conf" /etc/bonk-discord/rehearsal.toml
sudo systemctl daemon-reload

sudo systemctl start "$UNIT" || fail "the service does not start without a network"
sleep "$WATCHDOG"
[ "$(shows ActiveState)" = active ] || fail "the service does not stay up"
[ "$(shows NRestarts)" = 0 ] || fail "the watchdog restarted the service"
[ "$(shows User)" = bonk-discord ] || fail "the service runs as $(shows User)"
answer=$(curl -s http://127.0.0.1:8787/ping)
[ "$(jq -r .version <<< "$answer")" = "$VERSION" ] || fail "unexpected answer: $answer"
[ "$(jq -r .status <<< "$answer")" = disconnected ] || fail "unexpected state: $answer"

sudo apt-get purge -y bonk-discord
left=$(sudo find /etc /var -name 'bonk-discord*' ! -path '/etc/systemd/system/*' ! -path '/var/lib/systemd/*' ! -path '/var/log/*' 2> /dev/null || true)
[ -z "$left" ] || fail "the purge leaves $left"
