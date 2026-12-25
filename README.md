# Siege

A physics siege game for desktop and browser. You aim a trebuchet at a castle and bring a ram up to
its gate; both engines are simulated, the castle is a thousand and more rigid blocks, and it breaks where
you hit it. It is held by a garrison that shoots back, mends and falls with its walls. Every seed is
another castle.

![A limestone castle and its garrison](docs/pictures/garrison.jpg)

**Play: <https://moenarch-games.github.io/siege/>** (WebGPU, or WebGL 2 where a browser has none)

## How to play

A castle stands before you: a curtain wall with towers and a gatehouse, and a keep or a hall inside
that carries the defenders' banner. You win when

- a **way in** is open, through a wall, a tower or the gate, 2.4 m wide and no higher than 1.9 m to climb,
  and has stayed open for some seconds, for the men-at-arms hold it that long (at once if none is left);
- the **garrison gives up**, because it has lost too many people, its engines or its gate. Its bar shows
  how much fight is left in it and, with a mark, where it breaks;
- the tower with the **banner** is down. (The banner alone does not count while its tower stands.)

You lose when there is nothing left to do it with: no stones, or nobody to work the trebuchet, and nobody
to push the ram. Both engines can work at the same time. The dotted trace of the last stone (orange) and
the one before (grey) helps to correct the aim.

Castles differ in plan, size, height and stone: brick and sandstone break soonest, limestone holds
longer, granite longest. Towers are the strongest places. The gate's doors are oak and barred: stones
mostly bounce off them, they are the ram's work. Choose **Easy**, **Normal** or **Hard** with the castle: a
hard one is built higher and of harder stone, stands on a hill, has a portcullis before its doors and
leaves you less to spend. It is also held by more people, who shoot farther and straighter and have more to
mend with.

| | |
| --- | --- |
| Turn a setting | click − and + (hold to repeat), or ↑ ↓ to choose and ← → to turn |
| Choose trebuchet or ram | T, or their names |
| Work the engine | Space, or the button: loose the stone; or roll the ram up, let its beam go, and heave |
| Take the ram back out of reach | B |
| Haul the trebuchet to the next side of the castle | G or Tab, or ‹ and › (only while it is loaded) |
| Stop time, to look and to set things up | P |
| Show how far their arrows reach | V |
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
- **Stand back**: farther from the walls fewer arrows arrive, and a stone is harder to place.
- **Mantlets**: shields before the crew. Setting them up takes time, and a bolt goes through one.

The ram strikes by its own weight and speed. Let the beam go, and press again just before it strikes, when
the mark is in the gold: the crew throws itself behind it. Three good ones in a row and they are in step,
and push harder. Every blow shakes stones loose above the gate, which fall on the ram's roof.

- **Draw**: farther back strikes harder and takes longer.
- **Trunk**: heavier strikes harder and is slower to bring up; it is changed only in camp.
- **Strike**: at the seam the blow goes into the bar, beside it into one leaf.
- **Hides**: hung lower they keep more arrows off the crew and make the ram heavier.

![The ram at a brick castle's gate](docs/pictures/ram-at-the-gate.jpg)

### Against the garrison

Each engine is worked by its crew, and each crew shows as dots in the panel: white is fit, orange is hurt
and works at half speed. A few more wait in reserve. A crew with too few left runs.

| They | You |
| --- | --- |
| **shoot** at every crew inside the red line, at the ram first | put up mantlets, stand farther back, hang hides on the ram; or throw a stone on the wall walk they stand on |
| **drop stones** on the ram at the gate | bring it up once the wall over the gate is thinned out; hides help |
| **answer the trebuchet** from a tower, closer with every bolt; the ring on the ground shows where it aims | hit the engine or bring down its tower; or move, and it has to find you again |
| **prop the gate** from behind | strike on without a pause, until their timber is gone |
| **bar a low breach** with timber | throw at them while they work, or through the timber |
| **duck** when a stone comes at them | nobody shoots while they are down: a good moment for the ram |

Taken back out of reach (B), the ram's crew binds up its wounds.

| | |
| --- | --- |
| ![The ram under arrows](docs/pictures/ram-under-arrows.jpg) Hides on the ram, and archers over the gate | ![A crew behind its mantlets](docs/pictures/crew-behind-mantlets.jpg) The trebuchet's crew behind mantlets |
| ![Just before](docs/pictures/tower-engine-before.jpg) A stone comes at the engine on a tower… | ![A moment later](docs/pictures/tower-engine-hit.jpg) …and takes it and its crew off |
| ![Menders](docs/pictures/mending-a-breach.jpg) Men-at-arms bar a breach | |

More pictures are in [docs/pictures](docs/pictures/README.md).

## Run it

```sh
scripts/fetch-kits.sh                      # the models, about 12 MB
cargo run --release -p siege-client        # Linux needs libasound2-dev
scripts/build-web.sh                       # the page, into web/dist
python3 -m http.server -d web/dist
```

Without the models the game draws plain stand-ins.

The page keeps the castle's seed and difficulty in its address (`?seed=1066&difficulty=hard`), so a link
shows the same castle; `--seed 1066 --difficulty hard` does it natively. `?renderer=webgl2` on the page's address forces the WebGL 2 path. `--shots 2:12:5:30` (or `?shots=` on
the page) fires shots given as heading, counterweight, sling and release; `--plan both` (or `?plan=both`)
has a gunner play the whole siege.

Contributors start at [AGENTS.md](AGENTS.md); what is decided and what is open is in the
[Decision Atlas](docs/decisions/atlas.md).
