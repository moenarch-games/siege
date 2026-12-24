#!/usr/bin/env bash
# Fetches the pinned castle kit (asset-tooling's release `siege-castle`, pin
# assets/siege-castle.pin.json) into target/siege-castle/kit.tar. The release is rolling: one that
# was published anew fails here until the pin is moved, and scripts/gen-parts.py run after it.
#
#   scripts/fetch-castle-kit.sh [--from TAR]
set -euo pipefail
cd "$(dirname "$0")/.."

pin=assets/siege-castle.pin.json
out=target/siege-castle/kit.tar
field() { python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))[sys.argv[2]])' "$pin" "$1"; }
sha="$(field sha256)"
is_pinned() { [[ -f "$1" ]] && echo "$sha  $1" | sha256sum --check --status; }

if is_pinned "$out"; then
  exit 0
fi
mkdir -p "$(dirname "$out")"
if [[ "${1:-}" == --from ]]; then
  cp "$2" "$out.new"
else
  # The kit is about 10 MB.
  curl --fail --location --silent --show-error --retry 3 --max-time 120 \
    --max-filesize 33554432 --output "$out.new" "$(field tar)"
fi
if ! is_pinned "$out.new"; then
  echo "$(field release): SHA-256 $(sha256sum "$out.new" | cut -d' ' -f1), pinned $sha (published anew? move $pin)" >&2
  rm -f "$out.new"
  exit 1
fi
mv "$out.new" "$out"
echo "castle kit ($sha) in $out"
