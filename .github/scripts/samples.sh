#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

OUT=$(realpath "${1:?usage: samples.sh <folder>}")
export SOURCE_DATE_EPOCH=1767225600 TZ=UTC
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

mkdir -p "$WORK/tree/boot"
truncate -s 2048 "$WORK/tree/boot/loader.img"
printf 'Sample image without an operating system.\n' > "$WORK/tree/README.txt"
find "$WORK/tree" -exec touch -d "@$SOURCE_DATE_EPOCH" {} +
truncate -s 432 "$WORK/mbr.bin"
printf '\353\376' | dd of="$WORK/mbr.bin" conv=notrunc status=none
truncate -s 512K "$WORK/efi.img"
mkfs.vfat --invariant -F 12 -n EFI "$WORK/efi.img" > /dev/null

iso() {
  xorriso -as mkisofs -quiet --modification-date=2026010100000000 --set_all_file_dates 2026010100000000 \
    -V "$1" -o "$2" -b boot/loader.img -no-emul-boot -boot-load-size 4 "${@:3}" "$WORK/tree" 2> "$WORK/log" \
    || { cat "$WORK/log" >&2; exit 1; }
}

iso SAMPLE_LINUX "$OUT/linux.iso" -isohybrid-mbr "$WORK/mbr.bin" -eltorito-alt-boot \
  -e --interval:appended_partition_2:all:: -no-emul-boot -append_partition 2 0xef "$WORK/efi.img"
iso SAMPLE_DISC "$OUT/disc-only.iso"
head -c 65536 "$OUT/linux.iso" > "$OUT/truncated.iso"
xz --stdout --threads=1 -6 "$OUT/linux.iso" > "$OUT/linux.iso.xz"
printf 'Not a disk image.\n' > "$OUT/notes.txt"
(cd "$OUT" && sha256sum linux.iso linux.iso.xz disc-only.iso > SHA256SUMS)
