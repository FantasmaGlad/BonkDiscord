# shellcheck shell=bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad

API=https://api.github.com/repos/FantasmaGlad/BonkDiscord/releases
KEYRING=$ROOT/usr/share/bonk-discord/release-key.gpg

latest_version() {
  curl -fsSL --retry 3 --max-time 60 "$API/latest" | jq -er '.tag_name | ltrimstr("v")'
}

download() {
  local folder=$1 version=$2 name url
  curl -fsSL --retry 3 --max-time 60 -o "$folder/release.json" "$API/tags/v$version" || return 1
  for name in "${@:3}"; do
    url=$(jq -er --arg name "$name" '.assets[] | select(.name == $name) | .browser_download_url' "$folder/release.json") \
      || return 1
    curl -fsSL --retry 3 --max-time 300 -o "$folder/$name" "$url" || return 1
  done
}

fetch() {
  local version=$1 folder=$WORK/$1 file deb
  file=$(package_file "$version")
  deb=$(basename "$file")
  mkdir -p "$folder"
  download "$folder" "$version" SHA256SUMS SHA256SUMS.asc "$deb" || fail "version $version: its files are not received"
  gpgv --quiet --keyring "$KEYRING" "$folder/SHA256SUMS.asc" "$folder/SHA256SUMS" \
    || fail "version $version: the signature of its hashes is wrong"
  grep -F "  $deb" "$folder/SHA256SUMS" > "$folder/expected" || fail "version $version: its hash is not published"
  (cd "$folder" && sha256sum --check --strict --quiet expected) || fail "version $version: its hash is wrong"
  { install -m 600 "$folder/$deb" "$file.part" && mv "$file.part" "$file"; } \
    || fail "version $version: its package is not kept"
}

obtain() {
  [ -f "$(package_file "$1")" ] || fetch "$1"
}
