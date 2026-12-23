# Siege

A physics siege game for desktop and browser. The README has how to play and the commands.

## Boundaries

- `siege-sim` owns the game: the field and its pieces (`field`), the siege engines (`engine`), structures as data (`structure`), what counts as a breach (`breach`), scenarios (`scenario`) and the rules (`siege`). It draws nothing and reads no input.
- An engine is a variant of `engine::Engine` with parameters (`Setting`s) and is simulated, not animated. A structure is a `Blueprint`: blocks with material and placement. New engines and castles extend these two.
- The simulation is deterministic: 60 ticks a second, no clock, no ambient randomness, `libm` for transcendental functions (`crates/siege-sim/clippy.toml` refuses the standard library's). `scripts/cross-build-hashes.sh` checks that native and `wasm32` agree bit for bit.
- Reusable physics, rendering, audio, input and settings belong in their own repositories, pinned by commit in `Cargo.toml`. Report what they lack there; keep a workaround here small and name its issue.
- `docs/decisions/atlas.md` separates the owner's decisions from open questions. Do not record your own choice as decided.

## Checks

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo test --workspace --locked`
- `scripts/cross-build-hashes.sh` after a change to the simulation
- `cargo run --release -p siege-sim --example range` sweeps where stones land; with shots as arguments (`HEADING:WEIGHT:SLING:RELEASE`) it fires them at the wall and prints the damage and the cost
