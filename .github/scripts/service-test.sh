#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

DEB=$(realpath "${1:?usage: service-test.sh <package>}")
ROOT=$(git rev-parse --show-toplevel)
EXAMPLE=d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a
UNIT=bonk-discord.service

sudo apt-get install -y --no-install-recommends "$DEB"
sed -e "s/^public_key = .*/public_key = \"$EXAMPLE\"/" -e 's/"0"/"1"/' "$ROOT/deploy/config.example.toml" \
  | sudo install -D -m 644 /dev/stdin /etc/bonk-discord/config.toml
sudo install -D -m 644 /dev/stdin "/etc/systemd/system/$UNIT.d/test.conf" << 'UNITS'
[Service]
Type=oneshot
WatchdogSec=0
Restart=no
LoadCredentialEncrypted=
ExecStart=
ExecStart=/usr/bin/true
UNITS
sudo systemctl daemon-reload
if ! sudo systemctl start "$UNIT"; then
  sudo journalctl -u "$UNIT" --no-pager -o cat
  exit 1
fi
sudo journalctl -u "$UNIT" --no-pager -o cat | grep -F 'machines,'
systemd-analyze verify /usr/lib/systemd/system/bonk-discord*.{service,timer}
sudo apt-get purge -y bonk-discord
