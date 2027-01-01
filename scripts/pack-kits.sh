#!/usr/bin/env bash
# Packs the game's own kits, assets/kits/<kit>, into target/kits/<kit>/kit.tar, the archives the game reads.
# The castle is shared with other games and comes from scripts/fetch-kits.sh.
#
#   scripts/pack-kits.sh
set -euo pipefail
cd "$(dirname "$0")/.."

for folder in assets/kits/*/; do
  kit="$(basename "$folder")"
  mkdir -p "target/kits/$kit"
  # Without a leading "./": the game asks for the names as they are.
  (cd "$folder" && tar --format=ustar -cf - -- *) > "target/kits/$kit/kit.tar"
done
