#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
OUT=$ROOT/target/tools
VERSION=$(jq -r .version "$ROOT/.github/bonk.json")
ARCH=$(uname -m)
SHA256=$(jq -er --arg arch "$ARCH" '.sha256[$arch]' "$ROOT/.github/bonk.json")
NAME=bonk-cli-$VERSION-linux-$ARCH
TARGET=$ARCH-unknown-linux-musl

mkdir -p "$OUT"
if [ "$("$OUT/bonk" --version 2> /dev/null || true)" != "bonk $VERSION" ]; then
  curl -fsSL --retry 3 -o "$OUT/$NAME.tar.gz" \
    "https://github.com/FantasmaGlad/Bonk/releases/download/v$VERSION/$NAME.tar.gz"
  echo "$SHA256  $OUT/$NAME.tar.gz" | sha256sum --check --quiet
  tar -xzf "$OUT/$NAME.tar.gz" -C "$OUT" --strip-components 1
  mv "$OUT/LICENSE" "$OUT/bonk-LICENSE.txt"
  if [ -f "$OUT/THIRD-PARTY-NOTICES.txt" ]; then mv "$OUT/THIRD-PARTY-NOTICES.txt" "$OUT/bonk-notices.txt"; fi
  rm "$OUT/$NAME.tar.gz"
fi
rustup target add "$TARGET" 2> /dev/null
(cd "$ROOT" && cargo build --quiet --locked --release -p bot-runner --target "$TARGET")
cp "$ROOT/target/$TARGET/release/bot-runner" "$OUT/bot-runner"
if [ -n "${GITHUB_ENV:-}" ]; then
  printf 'BONK=%s\nBOT_RUNNER=%s\n' "$OUT/bonk" "$OUT/bot-runner" >> "$GITHUB_ENV"
fi
printf 'export BONK=%q BOT_RUNNER=%q\n' "$OUT/bonk" "$OUT/bot-runner"
