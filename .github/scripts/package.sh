#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

ROOT=$(git rev-parse --show-toplevel)
OUT=${1:-$ROOT/target/dist}

pushd "$ROOT" > /dev/null
SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct)}
export SOURCE_DATE_EPOCH CARGO_INCREMENTAL=0
.github/scripts/tools.sh > /dev/null
.github/scripts/notices.py target/THIRD-PARTY-NOTICES.txt
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
printf 'bonk-discord (%s) stable; urgency=medium\n\n  * %s/releases/tag/v%s\n\n -- FantasmaGlad <support@bonk-os.app>  %s\n' \
  "$version" https://github.com/FantasmaGlad/BonkDiscord "$version" "$(date -u -R -d "@$SOURCE_DATE_EPOCH")" > target/changelog
gpg --batch --yes --dearmor -o target/release-key.gpg docs/security/bonk-discord-release-key.asc
for script in update watch; do deploy/bundle.sh "$script" > "target/$script"; done
cargo build --release --locked -p bonk-discord
mkdir -p "$OUT"
cargo deb --no-build --no-strip --locked -p bonk-discord --deb-revision "" --output "$OUT/"
ls -l "$OUT"
