# Siege

A physics siege game for desktop and browser. You aim a trebuchet at a castle wall; the trebuchet is
simulated, the wall is several hundred rigid blocks, and it breaks where you hit it.

**Play: <https://moenarch-games.github.io/siege/>** (WebGPU, or WebGL 2 where a browser has none)

## How to play

A curtain wall stands between two towers with the defenders' banner behind it. You have eight stones.
Open a gap in the wall that is 2.4 m wide and no higher than 1.9 m, or bring the banner down. The dotted
trace of the last stone (orange) and the one before (grey) helps to correct the aim.

| | |
| --- | --- |
| Turn a setting | click − and + (hold to repeat), or ↑ ↓ to choose and ← → to turn |
| Loose the stone | Space, or the button |
| Turn the camera | drag, or Q and E |
| Move the camera | right-drag, or W A S D |
| Zoom | wheel, or + and − |
| Views: field, engine, wall, follow the stone | 1 2 3 4 |
| Start over, sound | R, M |

On a touch screen one finger turns the camera, two move and zoom it.

- **Heading** turns the engine.
- **Counterweight**: heavier throws faster and farther.
- **Sling**: a longer one throws faster and lets go later.
- **Release**: higher lets go later, for a lower and flatter flight.

## Run it

```sh
cargo run --release -p siege-client        # Linux needs libasound2-dev
scripts/build-web.sh                       # the page, into web/dist
python3 -m http.server -d web/dist
```

`?renderer=webgl2` on the page's address forces the WebGL 2 path. `--shots 2:12:5:30` (or `?shots=` on
the page) fires shots given as heading, counterweight, sling and release.

Contributors start at [AGENTS.md](AGENTS.md); what is decided and what is open is in the
[Decision Atlas](docs/decisions/atlas.md).
