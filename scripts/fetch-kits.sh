#!/usr/bin/env bash
# Fetches the pinned kits, asset-tooling's releases `siege-castle`, `siege-garrison`,
# `siege-tower` and `siege-field`, as their pins assets/KIT.pin.json say, into target/KIT/kit.tar. The releases are
# rolling: one that was published anew fails here until its pin is moved, and scripts/gen-parts.py
# run after the castle's.
#
#   scripts/fetch-kits.sh [KIT --from TAR]
set -euo pipefail
cd "$(dirname "$0")/.."

fetch() {
  local kit=$1 from=${2:-}
  local pin=assets/$kit.pin.json out=target/$kit/kit.tar
  field() { python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))[sys.argv[2]])' "$pin" "$1"; }
  local sha
  sha="$(field sha256)"
  is_pinned() { [[ -f "$1" ]] && echo "$sha  $1" | sha256sum --check --status; }

  if is_pinned "$out"; then
    return
  fi
  mkdir -p "$(dirname "$out")"
  if [[ -n "$from" ]]; then
    cp "$from" "$out.new"
  else
    # The castle is about 10 MB, its people 2, the siege tower 1, the field 7.
    curl --fail --location --silent --show-error --retry 3 --max-time 120 \
      --max-filesize 33554432 --output "$out.new" "$(field tar)"
  fi
  if ! is_pinned "$out.new"; then
    echo "$kit: SHA-256 $(sha256sum "$out.new" | cut -d' ' -f1), pinned $sha (published anew? move $pin)" >&2
    rm -f "$out.new"
    exit 1
  fi
  mv "$out.new" "$out"
  echo "$kit ($sha) in $out"
}

if [[ "${2:-}" == --from ]]; then
  fetch "$1" "$3"
else
  fetch siege-castle
  fetch siege-garrison
  fetch siege-tower
  fetch siege-field
fi
