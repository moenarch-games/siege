# Siege

A physics siege game for desktop and browser. The README has how to play and the commands.

## Boundaries

- `siege-sim` owns the game: the field and its pieces (`field`), the siege engines (`engine`), structures as data (`structure`), the pieces they are built from (`parts`), generated castles (`castle`) and the hills under them (`mound`), what counts as a breach (`breach`), scenarios (`scenario`) and the rules (`siege`). It draws nothing and reads no input.
- An engine is a variant of `engine::Engine` with parameters (`Setting`s) and is simulated, not animated. A structure is a `Blueprint`: blocks with material and placement. New engines and castles extend these two.
- `Castle::generate(seed)` is all a seed decides: plan, materials, structure, stations and stones. `gunner` plays by itself; the checks use it to see that castles can be won.
- A castle's blocks sleep until something hits them. That is what makes a thousand of them affordable: at most `MOST_BLOCKS` in all and `MOST_IN_A_SECTION` in one structure, because a hit wakes that structure.
- `siege-client` shows it, natively and as the page: `game` runs the simulation at its fixed rate and turns input into `Command`s, `stage` draws the pieces (`stage/machine.rs` has one model per engine), `kit` gives them their looks by kit piece name, `hud` lists whatever `Engine::settings` returns, `gpu` is render-engine on a window, a canvas or offscreen. It never changes the simulation except through commands.
- `web/` is the page and `web/webgl.js` the WebGL 2 fallback on render-engine's mirror. Its JavaScript archive is pinned in `scripts/fetch-webgl.sh` and has to match the render-engine commit in `Cargo.toml`.
- The models are asset-tooling's `siege-castle` kit, pinned in `assets/siege-castle.pin.json`. `kit/art.rs` reads its tar, `kit/standin.rs` builds what the kit does not have, or everything when there is no tar. No art pipeline here: change a piece there.
- `parts/table.rs` is written by `scripts/gen-parts.py` from the pinned kit's descriptor, so what collides and what is drawn have one source. Moving the pin: fetch, run it, then the castle checks.
- The simulation is deterministic: 60 ticks a second, no clock, no ambient randomness, `libm` for transcendental functions (`crates/siege-sim/clippy.toml` refuses the standard library's). `scripts/cross-build-hashes.sh` checks that native and `wasm32` agree bit for bit.
- Reusable physics, rendering, audio, input and settings belong in their own repositories, pinned by commit in `Cargo.toml`. Report what they lack there; keep a workaround here small and name its issue.
- `docs/decisions/atlas.md` separates the owner's decisions from open questions. Do not record your own choice as decided.

## Checks

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo test --workspace --locked`
- `scripts/cross-build-hashes.sh` after a change to the simulation
- `cargo run --release -p siege-sim --example castles -- stand 1 60` after a change to castles, blocks or materials: whether that many seeds stand when woken. `win` has the gunner besiege each within its stones, `waste` spends them badly, `watch SEED SIDE` prints one siege stone by stone with what its ticks cost.
- `cargo run --release -p siege-sim --example range` sweeps where stones land; with shots as arguments (`HEADING:WEIGHT:SLING:RELEASE`) it fires them at the practice wall and prints the damage and the cost
- `cargo run --release -p siege-client -- --seed 3 --side 1 --frames 420 --shots 0:8:6:30 --view castle --screenshot out.png` after a visual change, and look at the picture. Without a GPU set `WGPU_FORCE_FALLBACK_ADAPTER=1` (lavapipe).
- `scripts/fetch-castle-kit.sh && python3 -I scripts/gen-parts.py --check` after moving the kit's pin
- `scripts/build-web.sh`, then `node scripts/check-web.mjs OUT` after a change to the page: it loads, aims and fires in headless Chromium on the WebGL 2 path
