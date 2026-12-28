#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

FOLDER=${1:?usage: deployed.sh <sources or installed scripts> <update | watch>}
NAME=${2:?usage: deployed.sh <sources or installed scripts> <update | watch>}
if [ -f "$FOLDER/bundle.sh" ]; then
  exec "$FOLDER/bundle.sh" "$NAME"
fi
cat "$FOLDER/$NAME"
