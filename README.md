# Siege

A physics siege game for desktop and browser. You aim a trebuchet at a castle and bring a ram up to
its gate; both engines are simulated, the castle is a thousand and more rigid blocks, and it breaks where
you hit it. Every seed is another castle.

![A limestone castle](docs/pictures/castle-limestone.jpg)

**Play: <https://moenarch-games.github.io/siege/>** (WebGPU, or WebGL 2 where a browser has none)

## How to play

A castle stands before you: a curtain wall with towers and a gatehouse, and a keep or a hall inside
that carries the defenders' banner. Open a way in anywhere, through a wall, a tower or the gate, that is
2.4 m wide and no higher than 1.9 m to climb, or bring down the tower with the banner. (The banner alone
does not count while its tower stands.) You have a number of stones, more for a high granite wall than for
a low brick one, and a ram whose crew has so much strength. Both can work at the same time. The dotted
trace of the last stone (orange) and the one before (grey) helps to correct the aim.

Castles differ in plan, size, height and stone: brick and sandstone break soonest, limestone holds
longer, granite longest. Towers are the strongest places. The gate's doors are oak and barred: stones
mostly bounce off them, they are the ram's work. Choose **Easy**, **Normal** or **Hard** with the castle: a
hard one is built higher and of harder stone, stands on a hill, has a portcullis before its doors and
leaves you less to spend.

| | |
| --- | --- |
| Turn a setting | click − and + (hold to repeat), or ↑ ↓ to choose and ← → to turn |
| Choose trebuchet or ram | T, or their names |
| Work the engine | Space, or the button: loose the stone; or roll the ram up, let its beam go, and heave |
| Take the ram back out of reach | B |
| Haul the trebuchet to the next side of the castle | G or Tab, or ‹ and › (only while it is loaded) |
| Another castle | N, or the button; click the seed to enter one |
| Turn the camera | drag, or Q and E |
| Move the camera | right-drag, or W A S D |
| Zoom | wheel, or + and − |
| Views: field, engine, castle, follow the stone | 1 2 3 4 |
| Start over, sound | R, M |

On a touch screen one finger turns the camera, two move and zoom it.

The trebuchet:

- **Heading** turns the engine.
- **Counterweight**: heavier throws faster and farther.
- **Sling**: a longer one throws faster and lets go later.
- **Release**: higher lets go later, for a lower and flatter flight.

The ram strikes by its own weight and speed. Let the beam go, and press again just before it strikes, when
the mark is in the gold: the crew throws itself behind it. Three good ones in a row and they are in step,
and push harder. Rolling up, drawing back and heaving cost the crew strength, and every blow shakes stones
loose above the gate, which fall on the ram's roof.

- **Draw**: farther back strikes harder and costs more.
- **Trunk**: heavier strikes harder and is slower to bring up; it is changed only in camp.
- **Strike**: at the seam the blow goes into the bar, beside it into one leaf.

![The ram at a brick castle's gate](docs/pictures/ram-at-the-gate.jpg)

More pictures are in [docs/pictures](docs/pictures/README.md).

## Run it

```sh
scripts/fetch-castle-kit.sh                # the castle's models, about 10 MB
cargo run --release -p siege-client        # Linux needs libasound2-dev
scripts/build-web.sh                       # the page, into web/dist
python3 -m http.server -d web/dist
```

Without the models the game draws plain stand-ins.

The page keeps the castle's seed and difficulty in its address (`?seed=1066&difficulty=hard`), so a link
shows the same castle; `--seed 1066 --difficulty hard` does it natively. `?renderer=webgl2` on the page's address forces the WebGL 2 path. `--shots 2:12:5:30` (or `?shots=` on
the page) fires shots given as heading, counterweight, sling and release.

Contributors start at [AGENTS.md](AGENTS.md); what is decided and what is open is in the
[Decision Atlas](docs/decisions/atlas.md).
