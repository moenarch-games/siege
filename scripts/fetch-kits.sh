#!/usr/bin/env bash
# Puts the kits into target/KIT/kit.tar, the archives the game reads. Siege's own are packed from assets/kits. The
# castle is shared with other games: it is asset-tooling's release `siege-castle`, as assets/siege-castle.pin.json
# says. That release is rolling: one that was published anew fails here until its pin is moved, and
# scripts/gen-parts.py run after it.
#
#   scripts/fetch-kits.sh [--castle TAR]
set -euo pipefail
cd "$(dirname "$0")/.."

for folder in assets/kits/*/; do
  kit="$(basename "$folder")"
  mkdir -p "target/$kit"
  # Without a leading "./": the game asks for the names as they are.
  (cd "$folder" && tar --format=ustar -cf - -- *) > "target/$kit/kit.tar"
done

pin=assets/siege-castle.pin.json
out=target/siege-castle/kit.tar
field() { python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))[sys.argv[2]])' "$pin" "$1"; }
sha="$(field sha256)"
is_pinned() { [[ -f "$1" ]] && echo "$sha  $1" | sha256sum --check --status; }

if is_pinned "$out"; then exit; fi
mkdir -p "$(dirname "$out")"
if [[ "${1:-}" == --castle ]]; then
  cp "$2" "$out.new"
else
  # About 10 MB.
  curl --fail --location --silent --show-error --retry 3 --max-time 120 \
    --max-filesize 33554432 --output "$out.new" "$(field tar)"
fi
if ! is_pinned "$out.new"; then
  echo "siege-castle: SHA-256 $(sha256sum "$out.new" | cut -d' ' -f1), pinned $sha (published anew? move $pin)" >&2
  rm -f "$out.new"
  exit 1
fi
mv "$out.new" "$out"
echo "siege-castle ($sha) in $out"
