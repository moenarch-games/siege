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

The web build uses Node 24 and the [pinned browser controller](https://github.com/moritzbrantner/phone-controller/tree/81abe4770c2917001258283803d91ebbdc63fb17). Phone pairing needs signaling and a direct WebRTC connection. Keyboard play works without a signaling service. The computer renders every view. Reduce the player count if the game runs slowly.

## A march of five castles

A single siege ends with itself. A **march** (**C**, or the button under the castle's name) has a before and an
after: five castles, one company, and nothing is done over.

- **People** who are lost stay lost. Of those who fall, two in three live if you take the castle, or leave it, with at
  least half of the day left, and one in three later. The hurt miss the next castle.
- **How you take it matters afterwards.** Whole walls are a roof: the hurt are back after one castle.
  Where a wall is breached or the banner's tower down, they lie in tents and miss two. Whole walls also leave
  eight stones worth throwing, broken ones six. So the ram's work costs people, and the trebuchet's costs stones.
- **Stones** that are thrown are gone. The wagons carry up to twelve, and the fields around a castle you leave give one.
- **You choose the way.** Between castles the map shows two ahead, each as the scout sees it and with what
  taking it gives: people who join, stones from a quarry, or an abbey, where nobody who falls is lost and all the hurt get
  well. One of the two always has work for the crew the seat asks for, and the map says which; it gives less.
  The other has none, for its walls are too strong for stones or its gate is bound with iron, and gives more. The first
  castle, where there is no choice, has none either.
- **Looks do not tell which is the right one.** Where the seat asks for the ram, the castle with work for its
  crew is now the harder of the two and now the easier; where it asks for the trebuchet, it is the harder one, but once
  too hard. So neither taking what is easy nor taking what is hard is enough. The map says in a line what each castle is
  to that crew.
- **Sometimes the work is too much.** Some castles with work are held like the seat. A
  crew that has learned nothing is beaten there, and what it costs in people or stones is missing afterwards; one that has
  taken a castle may do it, if the company has the people or the stones. Where the seat asks for the trebuchet it is the
  second or the third castle; where it asks for the ram, such gates and lighter ones take turns. The map says what you are
  short of, whether a lighter gate or a weaker wall comes later, and when the other castle is the one to take now.
- **One lesson can be enough.** Screens around the ram are what the seat's gate asks for; the planks a veteran crew brings
  help only over water. Once the crew knows all that the seat asks of it, the map says so, and what the other castle gives
  is worth more than going where the work is again. At a wall it is the other way round: a crew that has taken one castle
  opens the seat's only with nearly all the stones the wagons carry, a veteran one with far fewer.
- **Who is in first has learned it.** A lighter gate has light doors, no water before it and few bows
  over them, and beside it is a low wall, which looks easier. But stones that open the wall teach the trebuchet's
  crew: whoever wants to train the ram keeps them off it.
- **You may leave a castle.** *Raise siege* takes everybody away before it gets worse; a siege that is lost at
  dusk or with the last engine leaves all who fell behind. A castle left untaken gives nothing but one stone from its
  fields, and four archers of it go to the last one. That can be the price of letting the hurt come back first.
- **Your crews learn.** The crew by whose engine you came in is seasoned from the next castle on, and after a second one
  veteran. See below.
- **The last castle is the seat**, strong in everything but one: only the crew of one engine, the trebuchet
  or the ram, and only one that has learned, has a good chance there. The march is won if it falls, and over if it holds or
  fewer than three people are left.

The seat is what you march towards, and the map tells from the first day which crew it asks for:

| It falls | Because | What its lord has prepared against the others |
| --- | --- | --- |
| **through a wall** | its walls are low, though of granite cramped with iron: heavy stones break them, light ones hardly crack them | a gate bound with iron, which outlasts a day |
| **through the gate** | it is a plain one, under many bows of good shots: it takes screens, and enough people | walls of granite cramped so well that no stone cracks them |

It stands on a hill, where a tower leans back and those who come over its bridge one by one find everybody waiting: a tower
is for the castles on the way.

So a march is a plan: that crew has to take a castle on the way, the trebuchet's better two, and to come to the seat with its people
alive. That means turning away from the crew the first castle has just taught, whose way looks easy from then on, and from
the castle that gives more. Whoever takes what is easy, or always what is hard, comes to the seat with more people and stones and the wrong crew. Under each
castle the map names the way in that serves the seat best, what that usually costs, what it teaches, and how the seat would
look afterwards. On Easy the seat asks for no crew.

### What the scout's words mean

Every word stands for how often such a way in falls to a company like yours that is led sensibly and goes there, wherever the
castle stands on the march, whichever way it is and whatever the difficulty:

| The scout says | Of ten such ways in fall |
| --- | --- |
| **inviting** | nine or more |
| **fair** | seven to nine |
| **doubtful** | four to seven |
| **hard** | one to four |
| **hopeless** | fewer than one |

"Fair from 15 people" or "3 stones short" count to where a way begins to look fair. A word is about one way in, not about
the castle: stones that are meant to cover the ram may open a low wall beside a gate that looked hopeless. No ram breaks a
gate that is bound with iron, but a garrison that is under stones while a ram stands at its doors may give up behind them:
that counts, too, and with enough people such a gate can look fair.

### Crews that have learned

| | seasoned, after one castle | veteran, after two |
| --- | --- | --- |
| **Trebuchet** | throws stones of 450 kg, as far and as fast as others throw 300 | throws stones of 600 kg |
| **Ram** | hangs screens around it, under which hardly an arrow finds anybody | brings planks: water holds it up for seconds, not for most of a minute |
| **Tower** | builds a longer bridge, which reaches the wall from a slope no other tower can use | brings planks |

What a crew knows is in its people. They are called to their engine first, and those who fall take it with them: with fewer
than three at the trebuchet, four at the ram or six at the tower who know it, it is worked as by anybody. The hurt know it
again once they are back. So a crew is worth sparing, and which castle you take by which way is also what you learn.

A march is kept between visits, in the browser or in a file (`~/.local/share/siege/campaign.json`, or where
`SIEGE_CAMPAIGN` says). A siege you leave in the middle begins again with its morning. `?campaign=5&difficulty=hard`
(or `--campaign 5`) leads to the same march everywhere.

## How to play

A castle stands before you: a curtain wall with towers and a gatehouse, and a keep or a hall inside
that carries the defenders' banner. You win when

- a **way in** is open, through a wall, a tower or the gate, 2.4 m wide and no higher than 1.9 m to climb,
  and has stayed open for some seconds, for the men-at-arms hold it that long (at once if none is left);
- the **garrison gives up**, because it has lost too many people, its engines or its gate, and you can get
  in. Its bar shows how much fight is left in it and, with a mark, where it breaks: behind whole walls it
  holds out to nearly the last, and the mark jumps up as soon as a gap or the gate is open or your people are
  on a wall;
- your people from the siege tower **hold a stretch of wall**: three of them on it, none of the garrison,
  for as long as a breach has to be held;
- the tower with the **banner** is down. (The banner alone does not count while its tower stands.)

You lose when the day is over, or when there is nothing left to do it with: no stones, or too few people
for any engine. The dotted trace of the last stone (orange) and the one before (grey) helps to correct the
aim.

### Read the castle, then plan

Nobody ever had the means to make everything strong. Every castle is hard to take in two of these ways and
easier in the third, and before you spend anything the panel says what a scout has seen of each:

| Way in | What makes it hard | What helps |
| --- | --- | --- |
| **through a wall**, with stones | thick walls of limestone or granite: a breach takes more stones than you have | throw at the middle of a stretch, away from the towers, then at the highest thing that still bars the gap |
| **through the gate**, with the ram | a portcullis before heavier doors, often water before both; every bow that reaches the way there | a way laid over the water, archers taken off the wall first |
| **over a wall**, with the siege tower | water before every wall, or a hill that falls away right under them; an engine on a tower near it | the side that is dry and level; stones on whoever waits there |

What you have is the same at every castle of a difficulty: stones, people and daylight, and all three
engines draw on them. On a march it is what the company has left, and the scout tells what each way takes of that:
with fewer than 18 people the ram and the tower soon look hard, because they are.

- **People.** You have one company. The trebuchet takes 6 of them, the ram 8 and the tower 16, which is more
  than there are. Whoever is at no engine rests in camp, and is called when an engine is put to work or
  somebody there falls. So a second engine gets fewer hands and works slower, and one that finds too few in
  camp does not go. **B** sends an engine's people to rest and takes the ram or the tower back.
- **Wounds** are bound up in camp, which takes a while. A crew sent back in time returns whole.
- **Water** stops wheels. The people of a ram or a tower lay a way across where they stand, under the bows of
  the wall; a tower needs a firmer one, which takes two minutes. Masonry that has fallen in there does part of their work.
- **Daylight** runs down in the panel at the top. One engine after the other spares people and costs time.

Castles differ in plan, size, height and stone: brick and sandstone break soonest, limestone holds
longer, granite longest. Towers are the strongest places. The gate's doors are oak and barred: stones
mostly bounce off them, they are the ram's work. Choose **Easy**, **Normal** or **Hard** with the castle: a
hard one is built higher and of harder stone, its hill is steeper and its doors are heavier, and the day
is shorter. It is also held by more people, who shoot farther and straighter and have more to mend
with.

| | |
| --- | --- |
| Turn a setting | click − and + (hold to repeat), or ↑ ↓ to choose and ← → to turn |
| Choose trebuchet, ram or tower | T, or their names |
| Work the engine | Space, or the button: loose the stone; or roll the ram up, let its beam go, and heave; or send the tower, and let its bridge down |
| Send an engine's people to rest; the ram or the tower goes back out of reach | B |
| Haul the trebuchet to the next side of the castle | G or Tab, or ‹ and › (only while it is loaded) |
| Stop time, to look and to set things up | P |
| Show how far their arrows reach | V |
| Another castle | N, or the button; click the seed to enter one |
| Turn the camera | drag, or Q and E |
| Move the camera | right-drag, or W A S D |
| Zoom | wheel, or + and − |
| Views: field, engine, castle, follow the stone | 1 2 3 4 |
| Start over, sound | R, M |
| Go on a march, or leave it (it is kept) | C |
| On the map: march to a castle, another march | 1 2 or Space, N |

On a touch screen one finger turns the camera, two move and zoom it.

The trebuchet:

- **Heading** turns the engine.
- **Counterweight**: heavier throws faster and farther.
- **Release**: higher lets go later, for a lower and flatter flight.
- **Stand back**: farther from the walls fewer arrows arrive, and a stone is harder to place. Its four
  mantlets go with it; a bolt from an engine on a tower breaks one.

The ram strikes by its own weight and speed. Let the beam go, and press again just before it strikes, when
the mark is in the gold: the crew throws itself behind it. Three good ones in a row and they are in step,
and push harder. Every blow shakes stones loose above the gate, which fall on the ram's roof.

- **Draw**: farther back strikes harder and takes longer.
- **Trunk**: heavier strikes harder and is slower to bring up; it is changed only in camp.
- **Hides**: hung lower they keep more arrows off the crew and make the ram heavier.

![The ram at a brick castle's gate](docs/pictures/ram-at-the-gate.jpg)

The siege tower goes up to a wall, and its party over it. It is slow and high, so everybody sees where it is
bound for, and once it has gone its settings stay as they are. The panel says before that how it would go,
and the ground shows its way and where the bridge would lie: orange is good, red is not.

- **Stretch**: which wall. Look for a dry one that no engine on a tower can shoot along, with a gentle way up.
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

The crew of the chosen engine shows as dots in its panel: white is fit, orange is hurt and works at half
speed, and beside them how many rest in camp. A crew with too few left runs.

| They | You |
| --- | --- |
| **shoot** at every crew inside the red line, at the ram first | stand farther back, hang hides on the ram; or throw a stone on the wall walk they stand on |
| **drop stones** on the ram at the gate | bring it up once the wall over the gate is thinned out; hides help |
| **answer the trebuchet** from a tower, closer with every bolt; the ring on the ground shows where it aims | hit the engine or bring down its tower; or move, and it has to find you again |
| **prop the gate** from behind | strike on without a pause, until their timber is gone |
| **bar a low breach** with timber | throw at them while they work, or through the timber |
| **gather** where the tower is bound for, **burn** it with fire arrows and pitch, and turn their engine on it | wet hides; stones on the engine first and on the stretch while it rolls; the ram at the gate draws some of them away |
| **duck** when a stone comes at them | nobody shoots while they are down: a good moment for the ram |

| | |
| --- | --- |
| ![The ram under arrows](docs/pictures/ram-under-arrows.jpg) Hides on the ram, and archers over the gate | ![A crew behind its mantlets](docs/pictures/crew-behind-mantlets.jpg) The trebuchet's crew behind mantlets |
| ![Just before](docs/pictures/tower-engine-before.jpg) A stone comes at the engine on a tower… | ![A moment later](docs/pictures/tower-engine-hit.jpg) …and takes it and its crew off |
| ![Menders](docs/pictures/mending-a-breach.jpg) Men-at-arms bar a breach | |

More pictures are in [docs/pictures](docs/pictures/README.md).

## Run it

```sh
scripts/fetch-kits.sh && scripts/pack-kits.sh  # the models: fetches the castle (10 MB), packs our own
cargo run --release -p siege-client        # Linux needs libasound2-dev
scripts/build-web.sh                       # the page, into web/dist
python3 -m http.server -d web/dist
```

Without the models the game draws plain stand-ins, and nothing grows on the field.

The page keeps the castle's seed and difficulty in its address (`?seed=1066&difficulty=hard`), so a link
shows the same castle; `--seed 1066 --difficulty hard` does it natively. `?renderer=webgl2` on the page's address forces the WebGL 2 path. `--shots 2:12:30` (or `?shots=` on
the page) fires shots given as heading, counterweight and release; `--plan both` (or `?plan=both`)
has a gunner play the whole siege, `--plan tower` with the siege tower alone, `cover` with stones and the tower, `press` with ram and tower, `--plan all` with
everything and `--plan read` as the scout advises. `--tower 1:6.6:8:2` sends the tower with its settings in order.

Contributors start at [AGENTS.md](AGENTS.md); what is decided and what is open is in the
[Decision Atlas](docs/decisions/atlas.md).
