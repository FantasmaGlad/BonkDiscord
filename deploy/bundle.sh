#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

SOURCES=$(dirname "$0")
case ${1:-} in
  update) parts=(settings memory alerts failures package release rehearsal service attempt update) ;;
  watch) parts=(settings memory alerts failures watch) ;;
  *) echo "usage: bundle.sh <update | watch>" >&2; exit 2 ;;
esac
head -n 4 "$0"
for part in "${parts[@]}"; do
  grep -v '^# ' "$SOURCES/$part.sh"
done
