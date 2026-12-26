# Siege

A physics siege game for desktop and browser. You aim a trebuchet at a castle, bring a ram up to its gate
and push a siege tower up to its walls; all three engines are simulated, the castle is a thousand and more
rigid blocks, and it breaks where you hit it. It is held by a garrison that shoots back, mends and falls
with its walls. Every seed is another castle.

![A limestone castle and its garrison](docs/pictures/garrison.jpg)

**Play: <https://moenarch-games.github.io/siege/>** (WebGPU, or WebGL 2 where a browser has none)

## Split screen in the browser

Choose **Split screen** in solo play. Each player attacks their own copy of the same castle at the same difficulty. Switch engines, adjust a setting, choose a view and press **Act** to work the engine. A victory beats a defeat. The fastest victory wins.

Choose **Players** before the round. Players 1 and 2 can use the keyboard or phones. Players 3 and 4 each need a phone. Choose **Pair phone** above a view and scan its QR code on the same Wi-Fi. **Keys** shows both keyboard layouts.

Choose **Start together** once all views and required phones are ready. If a controller disconnects during play, everyone pauses. Pair a replacement or use the keyboard for the first two seats. Restart to change the player count. Phones stay paired until their seats are removed.

The web build uses Node 24 and the [pinned browser controller](https://github.com/moritzbrantner/multiplayer-setup-service/blob/1c8ebf7249fc12dd1b66e4bd6e64a924f46de63a/docs/adr/phone-controllers.md). Phone pairing needs signaling and a direct WebRTC connection. Keyboard play works without a signaling service. The computer renders every view. Reduce the player count if the game runs slowly.

## How to play

A castle stands before you: a curtain wall with towers and a gatehouse, and a keep or a hall inside
that carries the defenders' banner. You win when

- a **way in** is open, through a wall, a tower or the gate, 2.4 m wide and no higher than 1.9 m to climb,
  and has stayed open for some seconds, for the men-at-arms hold it that long (at once if none is left);
- the **garrison gives up**, because it has lost too many people, its engines or its gate. Its bar shows
  how much fight is left in it and, with a mark, where it breaks;
- your people from the siege tower **hold a stretch of wall**: three of them on it, none of the garrison,
  for as long as a breach has to be held;
- the tower with the **banner** is down. (The banner alone does not count while its tower stands.)

You lose when there is nothing left to do it with: no stones, or nobody to work the trebuchet, nobody to
push the ram, and a siege tower lost or without people. All engines can work at the same time. The dotted
trace of the last stone (orange) and the one before (grey) helps to correct the aim.

Castles differ in plan, size, height and stone: brick and sandstone break soonest, limestone holds
longer, granite longest. Towers are the strongest places. The gate's doors are oak and barred: stones
mostly bounce off them, they are the ram's work. Choose **Easy**, **Normal** or **Hard** with the castle: a
hard one is built higher and of harder stone, stands on a hill, has a portcullis before its doors and
leaves you less to spend. It is also held by more people, who shoot farther and straighter and have more to
mend with.

| | |
| --- | --- |
| Turn a setting | click − and + (hold to repeat), or ↑ ↓ to choose and ← → to turn |
| Choose trebuchet, ram or tower | T, or their names |
| Work the engine | Space, or the button: loose the stone; or roll the ram up, let its beam go, and heave; or send the tower, and let its bridge down |
| Take the ram or the tower back out of reach | B |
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

The siege tower goes up to a wall, and its party over it. It is slow and high, so everybody sees where it is
bound for, and once it has gone its settings stay as they are. The panel says before that how it would go,
and the ground shows its way and where the bridge would lie: orange is good, red is not.

- **Stretch** and **Aside**: which wall, and whether to its middle. Look for one that no engine on a tower
  can shoot along, with a gentle way up.
- **Bridge**: how high it is hinged. A little over the battlements is best: too low and it leans against
  them, too high and it hangs down on the walk too steep to run. A higher tower is heavier and tips sooner.
- **Party**: how many of the sixteen go over. The others push, and few push slowly.
- **Hides**: each layer keeps off fire and arrows and weighs on it, high up.

Nobody commands the party. It runs over the bridge two abreast and fights whoever is there; numbers and
footing decide. So clear the stretch first: a stone over the battlements takes the defenders off and
leaves the walk to stand on. A stone into the wall under the bridge takes your own people down with it.

| | |
| --- | --- |
| ![On its way](docs/pictures/siege-tower-on-its-way.jpg) On its way under fire | ![Lost](docs/pictures/siege-tower-lost.jpg) A tower lost |
| ![The bridge comes down](docs/pictures/bridge-falling.jpg) The bridge comes down… | ![Down](docs/pictures/bridge-down.jpg) …on a stretch the stones have cleared |
| ![Over the wall](docs/pictures/over-the-wall.jpg) The party on the wall | |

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
| **gather** where the tower is bound for, **burn** it with fire arrows and pitch, and turn their engine on it | wet hides; stones on the engine first and on the stretch while it rolls; the ram at the gate draws some of them away |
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
has a gunner play the whole siege, `--plan tower` with the siege tower alone and `--plan all` with everything.
`--tower 1:0:6.6:8:2` sends the tower with its settings in order.

Contributors start at [AGENTS.md](AGENTS.md); what is decided and what is open is in the
[Decision Atlas](docs/decisions/atlas.md).
