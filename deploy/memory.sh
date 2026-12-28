# shellcheck shell=bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad

keep() {
  printf '%s\n' "$2" > "$1.part" && mv "$1.part" "$1"
}

recall() {
  cat "${RUNTIME_DIRECTORY:?}/$1" 2> /dev/null || cat "${STATE_DIRECTORY:?}/$1" 2> /dev/null || true
}

remember() {
  if keep "${STATE_DIRECTORY:?}/$1" "$2"; then
    rm -f "${RUNTIME_DIRECTORY:?}/$1"
  else
    keep "${RUNTIME_DIRECTORY:?}/$1" "$2" || { echo "$1 is not kept" >&2; return 1; }
  fi
}

lists() {
  grep -qxF -- "$2" <<< "$(recall "$1")"
}

enlist() {
  local list
  if lists "$1" "$2"; then return 0; fi
  list=$(recall "$1")
  remember "$1" "${list:+$list$'\n'}$2"
}
