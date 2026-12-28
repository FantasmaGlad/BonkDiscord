#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

SCRIPTS=$(dirname "$(realpath "$0")")
. "$SCRIPTS/update-host.sh"

releases() {
  host
  expect "nothing newer" 1.0.0 0 "is the latest"
  offers "exit 0" '{"status":"disconnected","version":"1.1.0"}'
  expect "a newer release, while discord is down" 1.1.0 0 "version 1.1.0 is installed"
  holds "the previous package is kept" test -f "$CACHE_DIRECTORY/bonk-discord_1.0.0_$ARCH.deb"

  host
  package 1.1.0 "exit 0" '{"version":"1.1.0"}'
  release 1.1.0 other@example.invalid
  expect "a signature by another key" 1.0.0 1 "signature of its hashes is wrong"
  holds "a wrong signature refuses nothing for good" refused_nothing
  release 1.1.0 release@example.invalid
  package 1.1.0 "exit 0" '{"version":"other"}'
  expect "a package that is not the signed one" 1.0.0 1 "its hash is wrong"

  host
  printf '#!/bin/sh\nexit 99\n' > "$SANDBOX/other-updater"
  UPDATER=$SANDBOX/other-updater offers "exit 0" '{"version":"1.1.0"}'
  expect "an updater that replaces itself" 1.1.0 0 "version 1.1.0 is installed"
  holds "the new updater is in place" grep -q "exit 99" "$HOST/usr/lib/bonk-discord/update"

  host
  offers "exit 0" '{"version":"1.1.0"}'
  touch "$SANDBOX/no-address"
  expect "an installed version that gives no address" 1.0.0 1 "gives no address"
  holds "an address that is missing refuses nothing" refused_nothing
}

rehearsals() {
  host
  offers "exit 1" '{"version":"1.1.0"}'
  expect "a rehearsal that fails" 1.0.0 0 "its rehearsal fails"
  expect "a refused version" 1.0.0 0 "was refused before"

  host
  offers "exit 0" '{"version":"1.1.0"}'
  touch "$SANDBOX/sick"
  expect "a rehearsal that fails for each version" 1.0.0 1 "is not refused"
  holds "a machine that rehearses nothing refuses nothing" refused_nothing
  rm "$SANDBOX/sick"
  expect "the machine repaired" 1.1.0 0 "version 1.1.0 is installed"

  host
  offers "exec /usr/bin/sleep 60" '{"version":"1.1.0"}'
  REHEARSAL=1 expect "a rehearsal without an end" 1.0.0 0 "its rehearsal fails"
}

answers() {
  host
  offers "exit 0" ''
  expect "a version that does not answer" 1.0.0 0 "Version 1.0.0 is back"
  holds "the return is reported" grep -q "1.1.0 is refused" "$SANDBOX/alerts"

  host
  offers "exit 0" $'{"version":"1.1.0"}\n'
  expect "a version that answers once" 1.0.0 0 "Version 1.0.0 is back"

  host
  RESTLESS=1 offers "exit 0" '{"version":"1.1.0"}'
  expect "a version that restarts between two answers" 1.0.0 0 "Version 1.0.0 is back"

  host '{"status":"ok","version":"1.0.0"}'
  offers "exit 0" '{"status":"disconnected","version":"1.1.0"}'
  expect "a version that no longer reaches discord" 1.0.0 0 "Version 1.0.0 is back"

  host $'{"status":"ok","version":"1.0.0"}\n{"status":"disconnected","version":"1.0.0"}'
  offers "exit 0" '{"status":"disconnected","version":"1.1.0"}'
  expect "discord down during an installation" 1.0.0 1 "is not refused"
  holds "discord down refuses nothing" refused_nothing
  expect "discord still down" 1.1.0 0 "version 1.1.0 is installed"

  host $'{"version":"1.0.0"}\n'
  offers "exit 0" ''
  expect "a previous version that is back without an answer" 1.0.0 1 "needs attention"
  holds "a version that breaks the previous one is refused" grep -qx 1.1.0 "$STATE_DIRECTORY/refused"
}

mute_hosts() {
  host ''
  offers "exit 0" ''
  expect "a service mute before the installation" 1.0.0 1 "is not refused"
  holds "a service mute before refuses nothing" refused_nothing
  offers "exit 0" '{"version":"1.1.0"}'
  expect "a version that brings the answer back" 1.1.0 0 "version 1.1.0 is installed"
}

locks() {
  host
  offers "exit 0" '{"version":"1.1.0"}'
  touch "$SANDBOX/locked"
  expect "a lock held by another installation" 1.0.0 1 "is untouched"
  rm "$SANDBOX/locked"
  expect "the lock released" 1.1.0 0 "version 1.1.0 is installed"

  host
  offers "exit 0" ''
  touch "$SANDBOX/broken"
  expect "an installation that stops halfway" 1.0.0 0 "Version 1.0.0 is back"

  host
  offers "exit 0" ''
  touch "$SANDBOX/lock-later"
  expect "a lock during the return" 1.1.0 1 "version 1.0.0 is not back"
  holds "a return that waits refuses nothing" refused_nothing
  rm "$SANDBOX/locked"
  expect "the return after the lock" 1.0.0 0 "Version 1.0.0 is back"
  holds "the version that waited is refused" grep -qx 1.1.0 "$STATE_DIRECTORY/refused"

  host
  offers "exit 0" ''
  touch "$SANDBOX/lock-later"
  updates 1
  rm "$SANDBOX/locked"
  package 1.2.0 "exit 0" '{"version":"1.2.0"}'
  PATH=$SANDBOX/bin:$PATH dpkg --install "$SANDBOX/releases/bonk-discord_1.2.0_$ARCH.deb" > /dev/null
  expect "a version installed by hand during the return" 1.2.0 0 "version 1.2.0 is the latest"
}

cut_installations() {
  local point
  for point in "preinst 1.1.0" "postrm 1.0.0"; do
    host
    offers "exit 0" '{"version":"1.1.0"}'
    echo "$point" > "$SANDBOX/cut"
    updates 1
    holds "a cut in $point leaves the package half installed" is "half-installed 1.0.0"
    expect "the run after a cut in $point" 1.1.0 0 "version 1.0.0 is repaired"
    holds "a cut in $point refuses nothing" refused_nothing
  done

  host
  offers "exit 0" '{"version":"1.1.0"}'
  echo "postrm 1.0.0" > "$SANDBOX/cut"
  updates 1
  rm "$STATE_DIRECTORY/pending"
  expect "a half-installed package without a record" 1.1.0 0 "version 1.0.0 is repaired"

  host
  offers "exit 0" '{"version":"1.1.0"}'
  echo configure > "$SANDBOX/cut"
  updates 1
  holds "a cut leaves the package unpacked" is "unpacked 1.1.0"
  unpack_another
  expect "the run after a cut" 1.1.0 0 "version 1.1.0 is installed"
  holds "the package of another is not configured" is "unpacked 1.0.0" another

  host
  offers "exit 0" ''
  echo "postinst 1.1.0" > "$SANDBOX/cut"
  updates 1
  expect "the run after a cut on a mute version" 1.0.0 0 "Version 1.0.0 is back"
}

unpack_another() {
  local tree=$SANDBOX/another
  mkdir -p "$tree/DEBIAN"
  printf 'Package: another\nVersion: 1.0.0\nArchitecture: all\nMaintainer: test <test@example.invalid>\nDescription: test\n' \
    > "$tree/DEBIAN/control"
  dpkg-deb --root-owner-group --build "$tree" "$SANDBOX/another.deb" > /dev/null
  PATH=$SANDBOX/bin:$PATH dpkg --unpack "$SANDBOX/another.deb" > /dev/null
}

cut_returns() {
  local point
  for point in "preinst 1.0.0" "postrm 1.1.0" "postinst 1.0.0" installed; do
    host
    offers "exit 0" ''
    echo "$point" > "$SANDBOX/cut"
    updates 1
    holds "the return is cut in $point" test ! -f "$SANDBOX/cut"
    expect "the run after a return cut in $point" 1.0.0 0 "Version 1.0.0 is back"
    holds "a return cut in $point does not install the version again" lacks "(1.1.0) over"
    holds "a return cut in $point is reported once" alerts 1 "1.1.0 is refused"
  done
}

lacks() {
  ! grep -qF "$1" "$SANDBOX/log"
}

older_records() {
  host
  offers "exit 0" ''
  PATH=$SANDBOX/bin:$PATH dpkg --install "$SANDBOX/releases/bonk-discord_1.1.0_$ARCH.deb" > /dev/null
  echo "1.1.0 1.0.0" > "$STATE_DIRECTORY/pending"
  expect "a record of an earlier updater" 1.0.0 0 "Version 1.0.0 is back"

  host
  : > "$STATE_DIRECTORY/pending"
  expect "a record that is empty" 1.0.0 0 "is not readable"
}

reports() {
  host
  touch "$SANDBOX/offline"
  updates 7
  holds "seven failures are not reported" nothing_in "$SANDBOX/alerts"
  updates 1
  holds "the eighth failure in a row is reported" grep -q "Updates fail: 8" "$SANDBOX/alerts"
  updates 3
  holds "the failures are reported once" alerts 1 content
  rm "$SANDBOX/offline"
  expect "the network back" 1.0.0 0 "is the latest"
  holds "a success clears the count" grep -qx 0 "$STATE_DIRECTORY/trouble"

  host
  offers "exit 0" '{"version":"1.1.0"}'
  touch "$SANDBOX/offline"
  updates 7
  rm "$SANDBOX/offline"
  echo "postrm 1.0.0" > "$SANDBOX/cut"
  updates 1
  touch "$SANDBOX/offline"
  updates 1
  holds "a run that is killed counts as a failure" grep -q "Updates fail: 9" "$SANDBOX/alerts"

  host
  offers "exec /usr/bin/sleep 60" '{"version":"1.1.0"}'
  echo 7 > "$STATE_DIRECTORY/trouble"
  PATH=$SANDBOX/bin:$PATH REHEARSAL=2 timeout 1 "$HOST/usr/lib/bonk-discord/update" > "$SANDBOX/log" 2>&1 || true
  holds "a run that is stopped by its limit is reported" grep -q "Updates fail: 8" "$SANDBOX/alerts"
}

full_disks() {
  host
  touch "$SANDBOX/offline"
  ln -s /dev/full "$STATE_DIRECTORY/trouble.part"
  updates 9
  holds "a full disk is reported once" alerts 1 "Updates fail: 8"

  host
  offers "exit 1" ''
  ln -s /dev/full "$STATE_DIRECTORY/refused.part"
  ln -s /dev/full "$STATE_DIRECTORY/unsent.part"
  updates 2
  holds "a refusal on a full disk is reported once" alerts 1 "1.1.0 is refused"
}

unsent_alerts() {
  host
  offers "exit 1" ''
  touch "$SANDBOX/silent"
  expect "a refusal that nobody receives" 1.0.0 0 "the alert is not sent"
  updates 1
  rm "$SANDBOX/silent"
  updates 3
  holds "a refusal is received later, once" alerts 1 "1.1.0 is refused"

  host
  offers "exit 0" ''
  rm "$CREDENTIALS_DIRECTORY/alert-url"
  expect "a host without an address for the alerts" 1.0.0 0 "Version 1.0.0 is back"
  offers "exit 0" '{"version":"1.1.0"}'
  : > "$STATE_DIRECTORY/refused"
  expect "an installation without an address for the alerts" 1.1.0 0 "version 1.1.0 is installed"
}

for part in releases rehearsals answers mute_hosts locks cut_installations cut_returns older_records reports full_disks unsent_alerts; do
  "$part"
done
[ "$FAILED" -eq 0 ]
