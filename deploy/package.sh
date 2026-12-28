# shellcheck shell=bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad

PACKAGE=bonk-discord
LOCK_PATIENCE=${LOCK_PATIENCE:-300}
ARCH=$(dpkg --print-architecture)
export DEBIAN_FRONTEND=noninteractive NEEDRESTART_MODE=l

package_state() {
  dpkg-query -W -f '${db:Status-Status} ${Version}' "$PACKAGE" 2> /dev/null || true
}

package_file() {
  echo "$CACHE_DIRECTORY/${PACKAGE}_$1_$ARCH.deb"
}

patient_dpkg() {
  local end=$((SECONDS + LOCK_PATIENCE)) code
  while :; do
    code=0
    dpkg "$@" || code=$?
    if [ "$code" -ne 2 ] || [ "$SECONDS" -ge "$end" ]; then return "$code"; fi
    sleep 5
  done
}

configure_package() {
  local code=0
  patient_dpkg --configure "$PACKAGE" || code=$?
  [ "$code" -ne 2 ]
}

install_package() {
  apt-get -q -y -o DPkg::Lock::Timeout="$LOCK_PATIENCE" install --no-install-recommends "$(package_file "$1")"
}

put_back() {
  obtain "$1"
  patient_dpkg --install "$(package_file "$1")" || true
  [ "$(package_state)" = "installed $1" ]
}

repair() {
  local state version
  read -r state version <<< "$(package_state)"
  if [ "$state" != half-installed ]; then return 0; fi
  echo "the unpacking of the package was cut"
  put_back "$version" || fail "version $version is not repaired"
  echo "version $version is repaired"
}
