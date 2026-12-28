# shellcheck shell=bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad

PENDING=$STATE_DIRECTORY/pending
NUMBER='^[0-9]+\.[0-9]+\.[0-9]+$'

note() {
  keep "$PENDING" "$VERSION $PREVIOUS"$'\n'"$1 $BEFORE"$'\n'"$PING" && sync -f "$PENDING"
}

read_attempt() {
  { read -r VERSION PREVIOUS; read -r PHASE BEFORE; read -r PING; } < "$PENDING" || true
  PHASE=${PHASE:-forward}
  BEFORE=${BEFORE:-answers}
  [[ $VERSION =~ $NUMBER && $PREVIOUS =~ $NUMBER ]]
}

locate() {
  local found
  found=$(addresses) || found=
  PING=$(address local "$found")
  [ -n "$PING" ] || fail "the installed version gives no address to check"
}

settle() {
  if [ ! -f "$PENDING" ]; then return 0; fi
  if ! read_attempt; then
    echo "the record of an installation is not readable"
    rm "$PENDING"
    return 0
  fi
  echo "an installation of version $VERSION was cut"
  configure_package || fail "dpkg does not run"
  case "$PHASE $(package_state)" in
    *" installed $VERSION" | "back installed $PREVIOUS") resume ;;
    *" installed "* | "forward half-installed "*) rm "$PENDING" ;;
    *) resume ;;
  esac
}

resume() {
  [ -n "$PING" ] || locate
  if [ "$PHASE" = forward ]; then conclude; else give_back; fi
}

attempt() {
  BEFORE=$(level "$PREVIOUS")
  note forward || fail "the installation of version $VERSION is not recorded"
  install_package "$VERSION" || true
  case "$(package_state)" in
    "installed $PREVIOUS")
      rm "$PENDING"
      fail "version $VERSION is not installed, and version $PREVIOUS is untouched"
      ;;
    "half-installed "*)
      rm "$PENDING"
      repair
      fail "version $VERSION is not installed"
      ;;
  esac
  conclude
}

conclude() {
  if [ "$(package_state)" != "installed $VERSION" ] || ! serves "$VERSION" "$BEFORE"; then
    give_back
    return
  fi
  find "$CACHE_DIRECTORY" -name '*.deb*' ! -path "$(package_file "$VERSION")" ! -path "$(package_file "$PREVIOUS")" -delete
  rm "$PENDING"
  echo "version $VERSION is installed"
}

give_back() {
  note back || echo "the return to version $PREVIOUS is not recorded" >&2
  if [ "$(package_state)" != "installed $PREVIOUS" ]; then
    put_back "$PREVIOUS" || fail "version $PREVIOUS is not back"
  fi
  if [ "$BEFORE" != mute ]; then
    if serves "$PREVIOUS" "$BEFORE"; then
      refuse "it does not answer. Version $PREVIOUS is back."
      return
    fi
    if [ "$(level "$PREVIOUS")" = mute ]; then
      refuse "it does not answer, and version $PREVIOUS does not answer either: the service needs attention."
      exit 1
    fi
  fi
  rm "$PENDING"
  fail "version $VERSION is not refused: version $PREVIOUS is back, and does not serve as it should either"
}

refuse() {
  announce "Version $VERSION is refused: $1"
  enlist refused "$VERSION" || fail "the refusal of version $VERSION is not recorded"
  rm -f "$PENDING"
}
