#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

BONK=FantasmaGlad/Bonk
KEY=$PWD/.github/bonk-release-key.asc
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

tag=$(gh release view --repo "$BONK" --json tagName --jq .tagName)
version=${tag#v}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "unexpected tag: $tag" >&2; exit 1; }
if [ "$version" = "$(jq -r .version .github/bonk.json)" ]; then
  echo "bonk $version is already the simulated version"
  exit 0
fi
gh release download "$tag" --repo "$BONK" --dir "$WORK" --pattern SHA256SUMS --pattern SHA256SUMS.asc
gpg --batch --dearmor -o "$WORK/key.gpg" "$KEY"
gpgv --keyring "$WORK/key.gpg" "$WORK/SHA256SUMS.asc" "$WORK/SHA256SUMS"
published() {
  local hash
  hash=$(awk -v name="bonk-cli-$version-linux-$1.tar.gz" '$2 == name {print $1}' "$WORK/SHA256SUMS")
  [[ $hash =~ ^[0-9a-f]{64}$ ]] || { echo "no hash for bonk $version on $1" >&2; exit 1; }
  echo "$hash"
}
x86_64=$(published x86_64)
aarch64=$(published aarch64)
jq -n --arg version "$version" --arg x86_64 "$x86_64" --arg aarch64 "$aarch64" \
  '{version: $version, sha256: {x86_64: $x86_64, aarch64: $aarch64}}' > .github/bonk.json
echo "version=$version" >> "${GITHUB_OUTPUT:-/dev/stdout}"
