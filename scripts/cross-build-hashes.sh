#!/usr/bin/env bash
# Checks that native and `wasm32` builds play the same siege bit for bit: runs siege-sim's
# `state_hashes` example natively and as wasm32-wasip1 under Node's WASI (scripts/wasi-run.mjs)
# and fails at the first state that differs. It plays the practice wall and a generated castle with
# the ram at its gate tick by tick, one with a siege tower at its wall, and sets a hundred up.
#
#   scripts/cross-build-hashes.sh
#
# Needs Node 20+ and the wasm32-wasip1 target (added here when rustup is there).
set -euo pipefail
cd "$(dirname "$0")/.."

out="target/cross-build-hashes"
mkdir -p "$out"

if command -v rustup >/dev/null && ! rustup target list --installed | grep -qx wasm32-wasip1; then
  rustup target add wasm32-wasip1
fi

cargo build -p siege-sim --example state_hashes --locked
cargo build -p siege-sim --example state_hashes --locked --target wasm32-wasip1

compare() {
  local name="$1"
  target/debug/examples/state_hashes "$@" >"$out/$name.native.txt"
  node --no-warnings scripts/wasi-run.mjs \
    target/wasm32-wasip1/debug/examples/state_hashes.wasm "$@" >"$out/$name.wasm32.txt"
  if ! cmp -s "$out/$name.native.txt" "$out/$name.wasm32.txt"; then
    echo "$*: native and wasm32 differ, first at:"
    diff "$out/$name.native.txt" "$out/$name.wasm32.txt" | head -4
    return 1
  fi
  echo "$*: native and wasm32 agree on $(wc -l <"$out/$name.native.txt") states"
}

compare wall 1800 &
wall=$!
compare castle 10 3000 &
castle=$!
compare tower 3 5400 &
tower=$!
compare castles 100
wait "$wall"
wait "$castle"
wait "$tower"
