# Siege

A physics siege game for desktop and browser. You aim a trebuchet at a castle; the trebuchet is
simulated, the castle is a thousand and more rigid blocks, and it breaks where you hit it. Every seed
is another castle.

**Play: <https://moenarch-games.github.io/siege/>** (WebGPU, or WebGL 2 where a browser has none)

## How to play

A castle stands before you: a curtain wall with towers and a gatehouse, and a keep or a hall inside
that carries the defenders' banner. Open a way in anywhere, through a wall, a tower or the gate, that is
2.4 m wide and no higher than 1.9 m to climb, or bring the banner down. The number of stones depends on
the castle: a high granite wall allows more than a low brick one. The dotted trace of the last stone
(orange) and the one before (grey) helps to correct the aim.

Castles differ in plan, size, height and stone: brick and sandstone break soonest, limestone holds
longer, granite longest. Towers are the strongest places; the gate's doors are oak and barred.

| | |
| --- | --- |
| Turn a setting | click − and + (hold to repeat), or ↑ ↓ to choose and ← → to turn |
| Loose the stone | Space, or the button |
| Haul the engine to the next side of the castle | G or Tab, or ‹ and › (only while it is loaded) |
| Another castle | N, or the button; click the seed to enter one |
| Turn the camera | drag, or Q and E |
| Move the camera | right-drag, or W A S D |
| Zoom | wheel, or + and − |
| Views: field, engine, castle, follow the stone | 1 2 3 4 |
| Start over, sound | R, M |

On a touch screen one finger turns the camera, two move and zoom it.

- **Heading** turns the engine.
- **Counterweight**: heavier throws faster and farther.
- **Sling**: a longer one throws faster and lets go later.
- **Release**: higher lets go later, for a lower and flatter flight.

## Run it

```sh
scripts/fetch-castle-kit.sh                # the castle's models, about 10 MB
cargo run --release -p siege-client        # Linux needs libasound2-dev
scripts/build-web.sh                       # the page, into web/dist
python3 -m http.server -d web/dist
```

Without the models the game draws plain stand-ins.

The page keeps the castle's seed in its address (`?seed=1066`), so a link shows the same castle;
`--seed 1066` does it natively. `?renderer=webgl2` on the page's address forces the WebGL 2 path. `--shots 2:12:5:30` (or `?shots=` on
the page) fires shots given as heading, counterweight, sling and release.

Contributors start at [AGENTS.md](AGENTS.md); what is decided and what is open is in the
[Decision Atlas](docs/decisions/atlas.md).
