# shellcheck shell=bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad

FIRST_REPORT=8
REMINDER=96
WORK=

fail() {
  echo "$1" >&2
  exit 1
}

finish() {
  local code=$?
  if [ -n "$WORK" ]; then rm -rf "${WORK:?}"; fi
  if [ "$code" -eq 0 ]; then
    remember trouble 0 || true
  else
    report trouble "$FIRST_REPORT" "$REMINDER" "Updates fail: COUNT attempts in a row. The installed version stays."
  fi
  send_announces
}

find_newer() {
  local state
  read -r state PREVIOUS <<< "$(package_state)"
  [ "$state" = installed ] || fail "the package is in the state ${state:-absent}"
  VERSION=$(latest_version) || fail "the latest version is not known"
  [[ $VERSION =~ $NUMBER ]] || fail "unexpected version: $VERSION"
  if ! dpkg --compare-versions "$VERSION" gt "$PREVIOUS"; then
    echo "version $PREVIOUS is the latest"
    return 1
  fi
  if lists refused "$VERSION"; then
    echo "version $VERSION was refused before"
    return 1
  fi
}

rehearse() {
  if rehearses "$VERSION"; then return 0; fi
  obtain "$PREVIOUS"
  rehearses "$PREVIOUS" || fail "version $VERSION is not refused: the rehearsal of version $PREVIOUS fails here too"
  refuse "its rehearsal fails. Version $PREVIOUS stays."
  return 1
}

update() {
  settle
  repair
  find_newer || return 0
  locate
  fetch "$VERSION"
  rehearse || return 0
  obtain "$PREVIOUS"
  attempt
}

trap finish EXIT
trap 'exit 143' TERM
lengthen trouble
WORK=$(mktemp -d)
update
