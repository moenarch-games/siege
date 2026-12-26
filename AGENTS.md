# Siege

A physics siege game for desktop and browser. The README has how to play and the commands.

## Boundaries

- `siege-sim` owns the game: the field and its pieces (`field`), the siege engines (`engine`), structures as data (`structure`), the pieces they are built from (`parts`), what closes a gate and how it gives way (`gate`), generated castles (`castle`) and the hills under them (`mound`), what counts as a breach (`breach`), scenarios (`scenario`), who is in it (`people`, `posts`, `missile`, `crew`, `garrison`) and the rules (`siege`). It draws nothing and reads no input.
- An engine is a variant of `engine::Engine` with parameters (`Setting`s) and is simulated, not animated. A `Siege` has several, each worked by its number. Ram and siege tower come up a `Route`. A structure is a `Blueprint`: blocks with material and placement. New engines and castles extend these two.
- A `Block`'s `Place` says where in its wall it stands (course, how far along, which end is a corner, foot or string course). The simulation ignores it; the client picks the stretch of masonry the block shows by it, so that walls run on across blocks. New structures have to give it.
- People are places, not bodies: `people` holds where each one stands and what they do, so a full garrison costs a sleeping castle nothing. `posts` is where the walls can be stood on and walked, each with the block that carries it, looked at only when something has moved. Whoever loses their footing or is thrown becomes a body until they lie still. Arrows and bolts (`missile`) are points stopped by the people and covers in their way. A stone that hits somebody does so because it was there: no dice.
- The garrison has a mind and a body: `garrison/mind.rs` gets a `Sight`, which is only what can be seen from the walls, and gives `Order`s; `garrison.rs` carries them out. Nothing the player has only chosen may get into `Sight`. Whoever else gives `Order`s could hold a castle.
- `GarrisonSpec::of` is all that difficulty changes about a garrison, `crew` how many hands an engine takes and what shelters them. The besiegers are one company: whoever is at no engine rests in its camp, and every band is filled from there. What a band can do follows from its hands at work.
- The siege tower (`engine/tower.rs`) is one body whose weight is where its timbers, hides and people are, pushed at its wheels; nothing holds it upright. `stretch` says where one could go, and `Siege::prospect` how it would, by the same numbers the physics uses: keep the two in step (`tests/tower.rs`). `storm` is what happens over the bridge. The garrison sees only where the tower is and which way it looks (`TowerSeen`).
- Water before a wall (`moat`) is flat ground that stops only wheels: a `Causeway` is laid by the engine's people, and stones that lie in its lane count towards it. It has no depth, and nothing sinks.
- What a gate is closed with is fixed until it gives: blows on it and on the ram are added up as `Hit`s (`Field::drain_hits`), they do not crack it like a block.
- `Castle::generate(seed, difficulty)` is all a seed decides: plan, materials, structure, water, stations, the garrison and what is `Strong`: two of walls, gate and ground, never all three. Stones, people and daylight depend on the difficulty alone. `scout` tells what each way in would take, for the panel and for `Plan::Read`; its estimates have to be measured again when a rule under them changes. `gunner` plays by itself, by a `Plan`: stones, the ram, the siege tower, two or all of them, or what the scout advises; the checks use it to see that castles can be won. `Heeds` says what of the garrison it takes notice of; leaving one out shows what that is worth.
- A castle's blocks sleep until something hits them. That is what makes a thousand of them affordable: at most `MOST_BLOCKS` in all and `MOST_IN_A_SECTION` in one structure, because a hit wakes that structure.
- `siege-client` shows it, natively and as the page: `game` runs the simulation at its fixed rate and turns input into `Command`s, `stage` draws the pieces (`stage/machine.rs` has one model per engine), `kit` gives them their looks by kit piece name, `hud` lists whatever `Engine::settings` returns, `gpu` is render-engine on a window, a canvas or offscreen. It never changes the simulation except through commands.
- `web/` is the page and `web/webgl.js` the WebGL 2 fallback on render-engine's mirror. Its JavaScript archive is pinned in `scripts/fetch-webgl.sh` and has to match the render-engine commit in `Cargo.toml`.
- The models are asset-tooling's kits `siege-castle`, `siege-garrison` and `siege-tower`, pinned in `assets/*.pin.json`. `kit/art.rs` reads the castle's tar: an asset per part, its variants the nodes, and the plain blocks' variants are windows of one wall, picked by `Place`. `kit/standin.rs` builds what the kit does not have, or everything when there is no tar. `kit/figures.rs` reads the other two: people are trees of rigid limbs moved by the kit's clips, `kit/folk.rs` poses them, and `stage/crowd.rs` draws each limb as an instance. No art pipeline here: change a piece there.
- `parts/table.rs` is written by `scripts/gen-parts.py` from the pinned kit's descriptor, so what collides and what is drawn have one source. Moving the pin: fetch, run it, then the castle checks.
- The simulation is deterministic: 60 ticks a second, no clock, no ambient randomness, `libm` for transcendental functions (`crates/siege-sim/clippy.toml` refuses the standard library's). `scripts/cross-build-hashes.sh` checks that native and `wasm32` agree bit for bit.
- Reusable physics, rendering, audio, input and settings belong in their own repositories, pinned by commit in `Cargo.toml`. Report what they lack there; keep a workaround here small and name its issue.
- `docs/decisions/atlas.md` separates the owner's decisions from open questions. Do not record your own choice as decided.

## Checks

Before a push, run here:

- `cargo fmt --all -- --check`
- `cargo clippy` and `cargo test --locked` for what changed: `-p siege-sim` or `-p siege-client`, and a test's name where one covers it
- `scripts/fetch-kits.sh && python3 -I scripts/gen-parts.py --check` after moving a kit's pin

CI (`Validate`) runs these on every pull request. Run one here only to reproduce a failure, with `heavy` in front:

- `rust`: `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo test --workspace --all-features --locked`, and `scripts/cross-build-hashes.sh`, the same siege on native and wasm32
- `wasm`: `cargo check --workspace --lib --target wasm32-unknown-unknown --locked`
- `castles`: `--example castles` as below, `stand 1 100` and `win 101 107` for each difficulty
- `browser`: `scripts/build-web.sh`, then `node scripts/check-web.mjs OUT` (needs Playwright): the page loads, aims, fires, rams the gate, plays a siege and sends the tower over a wall in headless Chromium on the WebGL 2 path. Its pictures are the run's artifact `web-check`: `gh run download RUN -n web-check`. Look at them after a change to the page

Tools for looking at a result, started with `heavy` here:

- `cargo run --release -p siege-sim --example castles -- stand 1 60` after a change to castles, blocks or materials: whether that many seeds stand when woken. `win 1 20 hard` has the gunner besiege each with what it gives, by every plan, `waste` spends it badly, `table 101 124 hard both ignores` adds up how sieges go by plan and by what the gunner ignores, and which way is best where (`sweep` is `all` without its tower), `watch SEED SIDE` prints one siege stone by stone with what its ticks cost.
- `cargo run --release -p siege-sim --example range` sweeps where stones land; with shots as arguments (`HEADING:WEIGHT:RELEASE`) it fires them at the practice wall and prints the damage and the cost
- `cargo run --release -p siege-sim --example arrows -- hard` shoots at crews at different distances and counts the wounds
- `cargo run --release -p siege-sim --example ramming -- SEED DIFFICULTY DRAW TRUNK HEAVE HIDES` prints every blow of a ram: impulse, harm, timing, what is left of gate, crew and ram, and the cost of a tick
- `cargo run --release -p siege-sim --example towering -- SEED DIFFICULTY held STRETCH BRIDGE PARTY HIDES` sends a siege tower and prints its lean, fire, bridge and storm as they go, and the cost of a tick by what it does. `empty` leaves the garrison out. `--example ways -- 101 132 hard` lists what every stretch of those castles offers it
- `cargo run --release -p siege-client -- --seed 3 --side 1 --frames 420 --shots 0:8:30 --view castle --screenshot out.png` after a visual change, and look at the picture. `--ram 1:1.6:0.3 --engine 1` has a crew work the ram, `--tower 1:6.6:8:2` sends the tower with those settings, `--look YAW:PITCH:DISTANCE:X:Y:Z` puts the camera anywhere, `--panels off` leaves the interface out, and `SIEGE_CASTLE_KIT=TAR`, `SIEGE_GARRISON_KIT=TAR` or `SIEGE_TOWER_KIT=TAR` draws a kit that is built but not yet pinned. `--plan both` has the gunner play. `docs/pictures` keeps a few of them. Without a GPU set `WGPU_FORCE_FALLBACK_ADAPTER=1` (lavapipe).
