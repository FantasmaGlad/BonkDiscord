#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

{ grep -rl packages.microsoft.com /etc/apt/sources.list.d || true; } | xargs -r sudo rm -f
sudo apt-get update
sudo apt-get install -y --no-install-recommends bubblewrap "$@"
sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0
