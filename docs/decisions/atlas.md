# Decision Atlas

The canonical map of product intent for Siege. **Decisions** are approved by the owner. **Questions**
are open: each says what is implemented meanwhile, which is an interim choice and not a decision.
Answered entries are never rewritten; a later Decision links to and supersedes them. New entries take
an issue-derived ID (`D2.i12`, `Q3.i12`) so parallel pull requests never collide.

What works today is described in the [README](../../README.md).

## Decisions

- **D1** (owner, 2026-12-23): Siege is a physics destruction game. The player sets up and aims
  trebuchets, rams and siege towers against generated castles, and the walls break into pieces where
  they are hit.
- **D2** (owner, 2026-12-23): Single-player first, with a small scope.
- **D3** (owner, 2026-12-23): The camera is an elevated free camera looking down on the field (orbit,
  pan, zoom), not first person.
- **D4** (owner, 2026-12-23): Siege is built on the owner's stack: physics-engine, render-engine,
  asset-tooling, game-audio, input-bindings and settings. Foundations are pinned by commit and never
  forked into the game; what they lack is asked for on the owning repository.
- **D5** (owner, 2026-12-24: "start the generated castles for Siege, use Blender of course"): Generated
  castles are the second milestone, and the models are built with Blender.
- **D6.i6** (owner, 2026-12-24: "start the ram milestone for Siege, improve the stonework"): The ram
  against the gate is the third milestone and the second engine, and the stonework has to look like
  stonework. This answered a report that recommended "the ram against the gate as the second engine, with
  tougher doors, the banner rule and a difficulty choice, plus a pass on the stonework", and said of the
  walls that they "look like a checkerboard of flat brown tiles rather than stonework". How each of these
  works is open below.
- **D7.i12** (owner, 2026-12-25: "start the defenders milestone for Siege"): The castle is defended. This
  answers of Q7 only whether the defenders act: they do. What they do, and everything else about them, is
  open below (Q19.i12 to Q27.i12).
- **D8.i17** (owner, 2026-12-26: "start the siege tower milestone for Siege"): The besiegers have a siege
  tower. How it works, what it can do and what is done against it is open below (Q28.i17 to Q36.i17).
- **D9.i26** (owner, 2026-12-27: "yes, make a campaign"): Siege has a campaign. This answered "Should there be a
  campaign in this form at all?" and with it the first half of Q44.i24. The details of its form (five castles, the
  last shown from the first day, the numbers) stay interim there.
- **D10.i26** (owner, 2026-12-27: "yes, go on"): A march goes on after a castle that is not taken. This answers
  Q47.i24, except what such a castle costs, which stays interim there.
- **D11.i30** (owner, 2026-12-28: "a habit should not keep up with a plan, go on"): On a march, no fixed habit may
  win as often as planning for the last castle. This answered "Should a habit be able to keep up with a plan? The
  worker and I recommend no; the next step would be to vary which of two castles is the harder one, so that neither
  habit fits" and settles the aim of Q64.i28. The next step named there is approved ("go on") and has not been built
  yet; until it is, one habit keeps up on each of Normal and Hard, as Q64.i28 tells. By which rules the aim is
  reached stays interim.
- **D12.i30** (owner, 2026-12-28: "yes, do both recommendations."): The last castle asks for one crew only, and of two
  castles ahead the one that does not suit that crew gives twice as much. This answered "Should the last castle ask for
  one crew only, and the other castle give twice as much? I recommend keeping both, because together they make the
  choice" and with it what Q58.i28 and Q59.i28 ask. The figures around it were not put to the owner one by one and
  stay interim there: how the seat is prepared, and that the gifts are 3 and 6.
- **D13.i30** (owner, 2026-12-28: "yes, works for me"): What a siege leaves behind for the next one is crews that
  learn. This answered "Are crews that learn the right thing for a siege to leave behind? You said 'pick something
  cool' and this was my pick; the last castle now builds on it", and with it Q54.i27 and Q50.i26. What each step of
  learning gives stays interim in Q54.i27.
- **D14.i30** (owner, 2026-12-28: "yes let's keep that."): The numbers of Normal and Hard are left alone until the
  owner has played a few marches. This answered "Normal and Hard are now harder for anyone who does not plan. I would
  leave them until you have played a few marches." It is agreement to wait, not a decision on the numbers: Q39.i23,
  Q55.i27 and Q60.i28 stay open.
- **D15.i34** (owner, 2026-12-30): The models live in this repository, with the recipes that build them. The owner had
  said of Household: "I think we shouldn't commit models to asset-tooling anymore, because it will bloat the repo. We
  should let the models be in household or create special kits and push them to moenarch-games, if we are dealing with
  shared assets." Asked whether the existing kits that only one game uses should move into that game, the owner
  answered "Yes". asset-tooling stays the tool.
- **D16.i43** (owner, 2027-01-02: "Merge as it is (Recommended)"): The scout's words are true, although habits win more by
  them. The option the owner chose read: "True words go live, no difficulty number changes. Habits stay clearly behind a
  plan; look at them again after you have played." This answers Q91.i43, whose numbers were put to the owner with it. How many
  words there are, which sieges count for them and what else Q92.i43 to Q97.i43 ask stays interim there.

## Questions

- **Q1** What wins a siege? Interim: a gap at least 2.4 m wide whose stones and rubble are no higher
  than 1.9 m, held for a second, or the fallen banner once its tower is down (Q15). A gate the ram has
  opened is such a gap: broken timber does not bar it, broken stone does.
- **Q2** How many tries? Interim (since the generated castles): six to fourteen stones, more for higher
  walls and tougher stone, about twice what the scripted gunner needs; since the ram, also its crew's
  strength (Q17.i6), and the siege is lost only when both are spent; a lost siege starts over at the same
  castle with the same settings.
- **Q3** How does the player aim? Interim: four settings in real units (heading, counterweight, sling,
  release), with the traces of the last two shots and no preview of the next one.
- **Q4** How soon should a wall fall? Interim: a well-aimed heavy stone breaks a few blocks and cracks
  their neighbours; a good player needs two to six stones.
- **Q5** How is the game controlled? Interim: as in the README's table; keys cannot be rebound and there
  is no gamepad.
- **Q6** Should broken castles stay as they fell between sieges, as in a campaign? Interim: every siege
  starts with a whole castle.
- **Q7** Do the defenders act? Interim: nobody is on the field; the castle only stands there.
- **Q8** What does the game look like? Interim (since the stonework, D6): naturalistic worn stone, brick
  and oak in low afternoon light, modelled in Blender. A wall is one masonry whose joints run across the
  blocks it breaks into, with a battered foot, squared corners and a corbelled course under the
  battlements; what a breach shows is rubble. Since the second pass on the land (2026-12-29) a castle stands
  in a country of its own seed: worn pasture with ways and ruts, a manor's strips of grain and plough, woods up
  hills to a horizon, and water with a bed, reeds and the castle in it. The besiegers have a camp, a causeway is
  brushwood and planks, and people walk, work, rest, cheer and fall in movements of asset-tooling's animation kit.
  All of it is `siege-field`, for the eye alone: the rules do not know of it. Whether it reads as the place the
  stonework belongs in is the owner's to say. Recommended next: ground that keeps the ruts and craters of a siege.
- **Q9** Where do the models live? Interpretation of D5, open to correction: asset-tooling builds the
  `siege-castle` kit with Blender (asset-tooling#1357) and Siege pins a release of it, takes the sizes and
  weights of the pieces from it, and draws stand-ins built in code when it is missing. Answered by D15.i34: the
  castle, which Medieval uses too, is shared and stays a release; the other three kits live here.
- **Q10** What does a castle consist of? Interim: a ward of four to six corners behind a curtain wall,
  round or square corner towers, a gatehouse with two flanking towers, battlements, and a keep or a hall
  with a stair turret that carries the banner, on flat ground or a mound of up to 3 m. Recommended to
  keep it this small, and to add outworks (moat, barbican) only with the engines that need them.
- **Q11** Which materials, and how much do they differ? Interim: limestone, sandstone, brick and granite
  walls, tile and slate roofs, oak doors and floors; a granite block takes 2.7 times the blow of a brick
  one. Recommended to keep: one can tell them apart from afar and they change how many stones one needs.
- **Q12** May the player choose the castle? Interim (since the ram): any seed can be entered or drawn
  anew, at one of three difficulties. Easy takes a step softer stone, lower walls and little or no mound,
  and gives two stones more; Normal is what the seed draws; Hard takes harder stone, higher walls on a
  hill, puts a portcullis before heavier doors and gives one stone less. The scripted gunner wins
  most castles of every level by stones alone or by the ram alone; Hard's gate takes about twice the blows
  and costs most of the crew. Recommended to keep, and to name the levels after something in the game once
  there is a campaign.
- **Q13** Where may the trebuchet stand? Interim: one place 66 m before each side of the castle, chosen
  between shots for free; every place faces a wall or the gate. Recommended to keep fixed places until
  there are several engines to set up, and then let the player drag them within a zone.
- **Q14** Is the gate a way in for stones too? Interim (since the ram): hardly. A blow on the doors counts
  only by what it has beyond what oak springs back from, and a flying stone's for a third, so stones open
  a gate mostly by breaking the piers it hangs in; the ram needs about seven good blows on Normal, and
  gentle ones do nothing. The bar gives first when struck at the seam, a leaf when struck beside it; both
  splinter and sag on the way. Recommended to keep.
- **Q15** May a stone bring the banner down by hitting it? Interim (since the ram): it falls, but it counts
  only once the tower it stood on is down as well, which is when no more than half of the blocks of that
  tower's upper half are still in their places. The page says so when it lies and the tower stands.
  Recommended to keep.
- **Q16.i6** How is the ram worked? Interim: three settings (how far the beam is drawn back, how heavy a
  trunk hangs in it, where it strikes), and one press a swing: the crew throws its weight behind the beam
  once, for a quarter of a second. Only what is done before the strike goes into the gate, so the right
  moment is just before it; a meter shows it. Up to three good ones in a row put the crew in step and make
  the next push up to half again as strong. Recommended to keep one press and no held button.
- **Q17.i6** What does it cost to go up to the gate while nobody defends the castle (Q7)? Interim: the
  crew's strength, which the way, a climb, a heavy trunk, every draw and heave and every stone in the way
  use up, and the ram itself: each blow shakes the battlements over the gate loose, what falls hits the
  roof, and after enough of it the ram breaks down. Nothing pretends that there are defenders.
  Recommended until there are some; a siege tower would come up the same kind of route at the same price.
- **Q18.i6** May both engines work at once? Interim: yes, each by its own time, and the player looks after
  one while the other is wound or drawn back. On Hard the scripted gunner wins more castles with both than
  with either. Recommended to keep.
- **Q19.i12** What do the defenders do, and what can they not do (Q7, D7.i12)? Interim: they stand on the
  wall walks, the towers and over the gate. Archers shoot at whoever of the crews is in reach, those at the
  ram first; men-at-arms drop stones on the ram and mend; an engine on a tower (none on Easy, one on
  Normal, two on Hard) answers the trebuchet, straighter with every shot until the trebuchet moves. They
  gather over the gate when the ram comes, duck when a stone comes at them, and know only what can be seen
  from the walls: not where the player is aiming. They fall with what they stand on. They do not shoot
  fire, pour anything, or rebuild masonry. Recommended to keep this list and to make it deeper, not longer.
- **Q20.i12** What are winning and losing now (Q1, Q2)? Interim: a way in wins once it has been held against
  the men-at-arms, 5 seconds on Easy, 8 on Normal, 9 on Hard, and at once when none of them is left; the
  banner counts as before (Q15); and the garrison can give up (Q23.i12). The siege is lost when nothing is
  left to take the castle with: no stones, or no crew at the trebuchet, and no crew at the ram. Recommended:
  it makes people, stones and time matter together, and nobody has to fight an assault by hand.
- **Q21.i12** How are the crews harmed, and what protects them (replaces the interim answer to Q17.i6)?
  Interim: six work the trebuchet and eight the ram, with a few in reserve (8 on Easy, 5, 4). An arrow
  wounds, a second one or a bolt puts out of the fight; the wounded work at half speed. A band
  with too few left runs. The player chooses up to four mantlets before the trebuchet, how far it stands back
  (safer, and less exact) and how far hides hang down the ram's sides (safer, and slower); the ram can be
  taken back out of reach, where wounds are bound up. Setting up takes the crew's time. The ram's old
  strength is gone. Recommended to keep.
- **Q22.i12** Is damage mended, and how fast? Interim: only with timber, of which there is a little (2, 4,
  6). Up to three men-at-arms prop the gate from behind (up to four props, each gives back a share of what was
  worn) or bar a gap that is already low; both take them some seconds, can be seen, and stop when they are
  hit. A stone or the ram goes through timber. Recommended to keep: masonry never grows back.
- **Q23.i12** When does the garrison give up? Interim: when what is left of its people, less an eighth for
  every engine lost and a seventh for a gate that stands open, falls to about half (52 % on Easy, 46 %,
  42 %). A bar in the panel shows it with the mark at which they break. Recommended to keep; how early they
  break decides how much a siege is about people instead of walls.
- **Q24.i12** What does difficulty change about them (Q12)? Interim: how many they are, how far (64, 72, 76 m)
  and how straight and fast they shoot, engines, timber, stones, how long they hold a way in and when they
  break. They think the same on every level and get nothing in secret. On Easy no arrow reaches the
  trebuchet. Recommended to keep.
- **Q25.i12** How does time pass while the player aims, now that somebody shoots back (Q18.i6)? Interim: it
  runs on, and P stops it: settings and orders can be given while it stands. Recommended to keep the pause;
  slowing down by itself while aiming would be the alternative if stopping feels like a trick.
- **Q26.i12** How is harm to people shown? Interim: without blood. Who is hurt wears a white bandage and
  works slower; who is out lies where they fell or fell with the wall; who gives up lifts their hands.
  Recommended to keep.
- **Q27.i12** Does the garrison ever come out? Interim: no. A sally against the ram would need people who
  fight each other, which D1 does not ask for. Recommended to leave it out.
- **Q28.i17** How is the siege tower worked, and what does the player decide about it (D8.i17)? Interim:
  five settings, all made in its camp and all with a price. The stretch of wall it goes to, and whether to
  its middle or 1.2 m aside of it; how high its bridge is hinged (3.6 to 8.4 m; higher is heavier and
  tips sooner); how many of its sixteen go over (4 to 12; whoever goes over does not push, so many go
  slowly); how many layers of wet hides it wears (0 to 3; they keep fire and arrows off and make it
  top-heavy). Then two presses: one sends it, one lets the bridge down. It can be taken back until then,
  and after. Recommended to keep: nothing about it is a matter of quick fingers.
- **Q29.i17** Where may it go, and how does one see it? Interim: to every stretch of curtain wall at least
  6 m long, straight up from the field; not to towers, not to the gate, which is the ram's. The panel says
  before it goes how high walk and battlements are, how steep the way is, whether the bridge will lie well,
  too low, too high or fall short, and whether the tower will stand, be top-heavy or tip; the way and the
  place of the bridge are drawn on the ground, orange when it is good and red when not. The rules behind it are the simulation's own.
  A castle on a hill may have no stretch for it. Recommended to keep.
- **Q30.i17** How are crossing the bridge and the fight on the wall decided, and can the player do anything
  about them? Interim: by nobody's hand. The party runs over two abreast as soon as the bridge lies well
  and goes for whoever is there. Those within reach press each other: two against one break a guard twice as
  fast, whoever is hurt or still stands on the bridge presses less, a man-at-arms counts double an archer.
  A guard that is broken is a wound, the second one puts out of the fight; there are no dice. The player
  decides beforehand: how many go, where, and how many defenders the stones have left up there, and may
  go on throwing beside the bridge. Recommended to keep: numbers and footing can be seen, and D2 asks for a small
  scope.
- **Q31.i17** What does it mean to hold a wall (Q1, Q20.i12)? Interim: three of the party on the walk and
  no defender left on that stretch, for as long as a breach has to be held (5, 8 and 9 seconds, less when few
  men-at-arms are left, at least 2), is a way in and wins; so does a garrison that gives up while they stand
  there. The siege is lost only when the tower is spent as well: burnt, broken, toppled, or without people.
  Recommended to keep one length for both ways in.
- **Q32.i17** What does the garrison do against a tower (corrects the interim answer to Q19.i12, which said
  that they do not shoot fire or pour anything)? Interim: it sees the tower come and, once it is within 32 m,
  which stretch it looks at; it does not know its settings. Archers move there and shoot fire at the tower
  and arrows at whoever pushes it; the engine on a tower turns on it and staves its storeys in; men-at-arms
  gather beside the place where the bridge will fall, throw pots of burning pitch once it is close, and close in
  when it is down. Recommended to keep fire for the tower alone: it is what its hides are for.
- **Q33.i17** May a castle have a ditch or other works before its walls (Q10)? Interim: no. The way is open
  field and the hill. Recommended as the next thing that makes castles ask for different plans, with a way to
  fill a ditch that costs time under arrows; not before the tower has been played.
- **Q34.i17** What does difficulty change about the tower (Q24.i12)? Interim: fire for 10, 26 and 40 arrows (a pot of pitch is three),
  besides what it changes anyway: more archers and men-at-arms, engines, higher walls on steeper hills. On Easy a
  tower without hides arrives; on Hard one alone is thrown back, and needs stones before and beside it.
  Recommended to keep for now. Measured with a gunner who heeds everything: with all three engines 24 of 24
  castles are won on Easy, 24 of 24 on Normal and 31 of 32 on Hard, against 24, 23 and 24 with stones and
  the ram; the tower alone wins 19, 12 and 4. On Hard which plan costs least differs from castle to castle; on
  Normal it is nearly always the one with the tower. If that is felt when playing, recommended to give Normal
  more fire before touching the tower itself.
- **Q35.i17** How is harm shown in the fight on the wall (Q26.i12)? Interim: as everywhere: a bandage, then
  lying down, or falling with the bridge, the tower or the wall. Blows are swings of an axe with nothing
  that shows a hit but the bandage. Recommended to keep.
- **Q36.i17** What is mending worth (Q22.i12)? Interim: as it was. Measured on
  32 Hard castles with stones and the ram: 24 are won, and 30 when the garrison has no timber, with a
  fifth fewer people lost, so mending is worth a quarter of what the garrison holds. What does not pay is to throw
  stones at the menders: a gunner who does not look at them wins 27. The answers that do are to
  strike at one place until it is through, and to go over the wall, where there is nothing to mend.
  Recommended to leave mending alone, and to let the panel say that timber has gone up, not that one should
  aim at it.
- **Q37.i23** Do the engines share what they need (Q18.i6, Q21.i12, Q28.i17)? Interim: yes, one company of
  people. A crew is called from the camp when its engine is first used, up to six for the trebuchet, eight
  for the ram, sixteen for the tower, and goes back when the engine is taken back or sent to rest; wounds are
  bound there. There are fewer people than all three crews need, so a second engine is had by leaving the
  first alone or by working short-handed. Before, every engine came with its own full crew, and using all
  three was right against every castle. Recommended to keep: it is the rule the others lean on.
- **Q38.i23** How long may a siege take (Q2)? Interim: until dusk. A siege is over at nightfall
  unless a way in or a wall is just being held. Without an end to the day, waiting for the wounded and
  using one engine after the other cost nothing. Recommended to keep; the length of the day is the first thing to turn when it feels hurried.
- **Q39.i23** What makes one castle ask for another plan than the next (Q10, Q33.i17)? Interim: a castle is
  strong in two of three things and weak in the third. Its walls are half as thick again and of hard stone, or thin, low
  and soft; its gate has a portcullis, tough doors and mostly water before it, or thin doors and an open way; the
  ground before its walls is water or a steep hill, or level and dry on some sides. What the
  besiegers bring no longer grows with the walls: eight stones, wherever they go (Q2). On 24 castles of
  each difficulty that nothing was tuned on, the scripted gunner's best siege (fewest people, then
  soonest) went through a wall, the gate and over a wall on 8, 7 and 9 on Easy, 9, 9 and 6 on Normal, 5, 10
  and 9 on Hard; by all three engines at once it won 24, 17 and 15, against 24 of 24 on each before.
  Recommended to keep two of three: when only one was strong, most plans won nearly everywhere.
- **Q40.i23** What does water before a wall do (an interim answer to Q33.i17, which stays open)? Interim: ram and tower
  cannot cross it. Whoever pushes them fills a lane first, by hand and within bowshot: three quarters
  of a minute for a full crew of the ram and two minutes for the tower's, whose way has to be firmer, longer for a small one, and the lane stays. Water is drawn as a strip of the
  ground, not as a dug ditch; stones and people on foot are not changed by it. Recommended to keep the rule and to give it
  a real ditch when graphics are next.
- **Q41.i23** What is the player told about a castle before anything is spent? Interim: how hard the way through a wall,
  through the gate and over a wall is (inviting, fair, hard), each with the reasons that count: height, thickness and
  stone of the lowest wall, portcullis, water, slope, engines on the towers. The judgement is worked
  out from the same numbers the rules use. It names the stretch that looks best for the tower, but not how to
  set an engine; after a lost siege
  the page says which way would have been the easiest. Recommended to keep; if it feels as if it
  plays the game for one, show the facts and leave the judgement out.
- **Q42.i23** Which settings does an engine keep (replaces parts of Q3, Q16.i6, Q21.i12, Q28.i17)? Interim:
  those for which a player can see that this castle wants another value. Gone are the length of the
  trebuchet's sling (now 6 m), its mantlets (always all four), where the ram strikes (always the middle) and
  the tower's 1.2 m aside. On eight Normal castles a scripted gunner did no better without mantlets or with a
  sling of 5 m on any; striking aside helped on one and hurt on six; going up aside helped on some, hurt on others,
  and nothing about the castle told which. Recommended to keep them out. The sling is the one a player may
  miss, because it is a true part of the engine.
- **Q43.i23** When does the garrison give up now (Q23.i12)? Interim: at the same losses as before, but only once
  somebody can get in: a gap or the gate is open, or the besiegers are on a wall. Behind whole walls
  they hold out until about one in seven is left. Before, shooting people off the battlements was the
  cheapest way to win most hard castles, whatever had been planned. Recommended to keep: giving up is
  what a way in earns early, not a way in of its own. Large castles are also held by a little fewer than
  before, and Hard ones by 15 archers and 7 men-at-arms instead of 16 and 8 at middling size.
- **Q44.i24** Is there a campaign, and what is it (Q6, Q12)? Interim: a march of five castles with one
  company, beside the single siege, which stays as it was. A seed decides the castles; the last is the
  hardest of six drawn and is shown from the first day. A siege alone counts its dead and forgets them; here
  "spare your people" and "take the cheap way in" have a price. Before these rules, five castles in a row
  with one company ended at the first to third castle on Normal and Hard. Now, on seeds the rules of the
  march were not tuned on, the gunner wins every march on Easy (12 seeds), and on Normal and Hard (24 seeds
  each) 13 and 6 when it follows the scout, 9 and 5 when it uses stones and ram everywhere (on the twelve of
  them that the scout had not been mended by either, Q49: 6 and 3, 4 and 2). All marches come to the seat,
  and the ones that are lost are lost there: with 16 people or more 27 of 44 are won on Normal and 16 of 32
  on Hard, with fewer 10 of 33 and 6 of 43. Easy asks nothing of a player who plans; that is the
  difficulty's own numbers (Q39), which a march leaves alone. Recommended to keep it, short, and to make it
  the first thing a new player is offered once it has been played by hand.
- **Q45.i24** What does a siege leave for the next (Q6, which stays open)? Interim: of those who fell, two
  in three live if the castle is taken, or the siege raised, with half of the day left, one in three if
  later, none if it is lost; the others are gone for good. Whole walls give the hurt a roof (they miss one
  castle) and five stones; a breached castle gives eight stones and no roof (they miss two). So broken
  castles matter afterwards by what they leave, but nobody comes back to one: the rubble of a siege is not
  kept. Recommended to keep the shares in thirds, which can be counted in the head; keeping the ruins
  themselves would need a march that returns to a castle.
- **Q46.i24** What is chosen between two castles? Interim: one of two castles that are not weak in the same
  thing, by what the scout tells and by what taking it gives: three or six people, three or six stones, or
  an abbey, where nobody who falls is lost and all the hurt are well at once. What looks harder gives more.
  There is no shop and no other resource; timber, engines and the length of the day are the same at every
  castle. On the same 24 seeds always taking what looks easiest won 12 marches on Normal and 7 on Hard,
  always what looks hardest 14 and 9; which of the two it was changed the end of 6 and of 10 marches. So the
  gains pay for the harder castle, neither habit is the answer, and the scout does not say which castle is
  the right one. Recommended to keep it at one choice of two.
- **Q47.i24** What if a castle is not taken? Interim: the march goes on without it. It gives nothing but
  three stones from its fields, and an archer and a man-at-arms of it are at the last castle. The player may
  raise the siege at any time and look for the fallen like one who has taken it; at dusk or with the last
  engine all of them are lost. The march is over when the seat holds or fewer than three people are left.
  Recommended to keep: it makes leaving a castle a decision instead of a defeat. The alternative is that one
  lost siege ends the march.
- **Q48.i24** May a siege of a march be done over? Interim: no; but one that is left in the middle, by
  closing the page or with C, begins again with its morning, because the state of a siege is not kept.
  Whoever wants to can undo a bad siege so. Recommended to leave it: closing it would mean keeping a
  thousand moving blocks, or punishing a closed browser.
- **Q49.i24** What does the scout count (Q41.i23)? Interim: also the archers who reach the ram before the
  gate, the timber that bars a breach again, and a company too small for an engine, which counts twice for
  ram and tower. It had called gates inviting that cost four to six of twenty people and beat off one attack
  in five, as many as walls to go over that it called fair. In a single siege this changes little (twelve
  castles each: Normal 10 won and 31 lost people instead of 11 and 37, Hard 9 and 23 as before); on a march
  whoever follows it takes 3.4 of the five castles on Normal and 2.5 on Hard, stones and ram everywhere 1.9
  and 1.6. What it still gets wrong are walls of the seat: called inviting or fair, with a full company, and
  lost at dusk. Recommended to keep, and to look at the seat's walls when a march has been played by hand.
- **Q50.i26** What should a siege leave behind for the next one (Q6, Q45.i24)? Asked that, the owner answered
  "pick something cool" (2026-12-27): the choice is delegated, not made. Interim: what
  Q45.i24 describes, the dead, the hurt and the stones, and crews that have learned (Q54.i27).
- **Q51.i26** What makes the seat something to march towards (Q44.i24, D9.i26)? Interim (Q55.i27 has replaced which castle
  it is): it is the hardest of six castles that a whole company (22 people, 10 stones) can still take fairly, no longer simply the hardest, and the
  seed decides which way in it is weakest in, so that some seats ask for stones and others for people. The map says
  what makes each way fair and how it looks to the company as it is. On marches 3501 to 3532 the seat fell to 40 of 60
  companies on Normal for which it looked fair or inviting at its gates, and to 16 of 68 for which it looked hard; on Hard
  34 of 39 and 22 of 88. So a lost march can mostly be foreseen. Fewer are won than before, though: following
  the scout, always the easiest and always the hardest castle won 11, 12 and 17 of 32 on Normal instead of 17, 19 and 20
  (on Hard 9, 15 and 16 instead of 14, 13 and 16).
  Recommended to keep the honest seat and to give the company something that helps it there (Q50.i26), not to soften it.
- **Q52.i26** What does the map tell of a castle on the way (Q46.i24)? Interim: beside what taking it gives, the way in
  that serves the seat best, what that usually costs, and how the seat would look to whoever is left. This may
  be another way than the easiest. Who chooses by it won 16 of the 32 marches on Normal and 16 of 32 on Hard: more than who
  follows the scout from castle to castle (11 and 9), no more than who always takes the hardest castle (17 and 16). Thrown for
  instead of played, 300 marches each, it was 212 against 169 and 193 on Normal and 163 against 138 and 112 on Hard. So planning
  is worth something, but little. Recommended to keep it, and to make the choice weigh more by what a siege leaves (Q50.i26).
- **Q53.i26** What do the scout's words mean (Q41.i23, Q49.i24)? Interim: so many people and so many stones make a way
  fair; whoever has them takes it more often than not, and whoever has fewer mostly does not. At twelve seats on each of Normal
  and Hard a company of 22 took 31 of 40 ways that looked fair or inviting and 7 of 32 that looked hard; before it was 6 of 11
  and 37 of 61. The word was wrong because the scout counted water and a portcullis for too much, called slopes fair where no
  tower gets its bridge to the wall, and thick granite cheaper than it is; and because the scripted gunner threw at the end of a
  wall that leans on a tower and wasted stones on engines. The length of the day (Q38) had little to do with it. Recommended to
  keep the words tied to played sieges like this, and to measure again after every change to garrison or engines. Done with
  Q54.i27: a green ram asks for at least 16 people (from smaller companies it took a third of the gates that looked fair), and
  from the tenth man-at-arms on a tower asks for many more (it took 9 of 27 such seats, 43 of 55 with fewer).
- **Q54.i27** Which thing is it that a siege leaves (Q50.i26)? Picked for the owner, not by them: a company that has learned.
  Interim: the crew whose engine brought the company in is seasoned at it from the next castle on, and veteran after a
  second one; there is no third step. Each step is a thing one can see, not a share: a trebuchet that throws 450 and then
  600 kg; screens around the ram, then planks over the water; a tower's bridge that reaches the wall from a slope, then
  planks. What a crew knows is in its people: the dead take it with them, the hurt are missing until they are back, and with
  fewer than three at the trebuchet, four at the ram or six at the tower who know it, it is lost to that siege. On marches
  4201 to 4232, Normal and Hard, veteran crews took the seat 119 times of 141, seasoned ones 27 of 43, green ones 25 of 72
  (whose companies were often smaller, too). A gate costs a green crew four people and a seasoned one. Recommended to keep it.
- **Q55.i27** Must the seat ask for a crew that has learned (replaces the choice in Q51.i26)? Interim: yes. Without that,
  learning made Normal nearly a walkover: thrown for, 237 of 300 marches were won by who always took the easiest castle,
  and 238 by who planned. So the seat is one of eight castles drawn, with more archers and men-at-arms than elsewhere, as few
  more as make it look hard to the company that sets out and fair to a whole one with one seasoned crew: 53 of 60 seats
  on Normal and all on Hard look hard on the first day. The map says so in these words. The scripted players still win 25
  to 27 of 32 on Normal unless they always take the hardest castle (13); on Hard 17 to 25. That is no walkover, but Normal is
  the easier end of what was meant. Easy keeps the smallest addition and is still always won; that is Q39's to answer.
  Recommended to keep, and to make Normal's seat stronger only if a person finds it easy, too.
- **Q56.i27** Are the three crews equally worth training? Interim: no. On those marches 183 of 256 companies went into the seat
  through a wall, 65 through the gate and 8 over a wall: the trebuchet's crew carries most marches, the ram's the rest, and
  the tower's seasoned bridge matters only where there is a slope. Recommended to leave it until a march has been played by
  hand, and then to give the tower's crew something that helps at any wall.
- **Q57.i27** Does planning for the seat pay (Q46.i24, Q52.i26)? Interim: against one habit only. Who chose by what the map says
  of the seat won 47 of 64 marches (4201 to 4232, Normal and Hard); who always took the hardest castle 30, the easiest 44, and
  who followed the scout from castle to castle 50. Whoever takes what is easy trains a crew by the way, and a veteran crew of
  any kind mostly opens the seat, so which one it is weighs little. A seat that only the crew it asks for can open did not
  change that when marches were thrown for. Recommended as the next step, not yet tried: of the two castles ahead let one
  teach the crew the seat asks for and give little, and the other give much and teach another, so that the choice costs something.
- **Q58.i28** What makes a plan for the seat pay (answers Q57.i27, replaces the choice in Q55.i27)? Interim: on Normal and Hard
  the seat asks for the crew of one engine, the trebuchet or the ram, and only for that one. It stands on a hill no tower gets
  up, and its lord has prepared against the other: a gate bound with iron behind low walls, or walls no stone cracks around a
  plain gate under many bows. The low walls are cramped with iron, so that light stones hardly crack them: 300 kg opened 8 such
  seats of 24, 450 kg 17, 600 kg 23. At the gate a crew with screens won 21 of 24, one without 1 of 24, though it had veterans
  at the trebuchet. The map says from the first day which crew it is. On marches 6101
  to 6164, Normal and Hard, which nothing was tuned on, who trained that crew won 89 of 128 and who chose by what the map says
  84; who followed the scout won 55, always the easiest castle 68, always the hardest 72, and who trained another crew 42.
  Before, on 5901 to 5964, planning won 77, following the scout 89 and the habits 76 and 60. Recommended to keep.
- **Q59.i28** What does the choice between two castles cost (Q46.i24, Q57.i27)? Interim: one of the two is always weak against
  the engine whose crew the seat asks for, and gives three people or stones; the other is strong against it and gives six.
  Before, the harder one gave more. So who trains for the seat comes there with fewer people and stones, and who takes
  more comes with the wrong crew. The first castle, which nobody chooses, suits another engine, too: as long as it did not, the
  habits got the right crew by accident, because the way of a crew that has learned looks easiest from then on, and on Hard they
  won as often as the planner. On Easy the seat asks for no crew and the harder castle still gives more. Recommended to keep.
- **Q60.i28** Has this changed how hard Normal and Hard are (Q39.i23, Q55.i27)? Interim: yes, in both directions, and as little
  as was needed. Castles on the way have two archers and a man-at-arms fewer on Normal and Hard, for before that a third of the
  first sieges failed by luck and took the plan with them; a castle left untaken sends two archers to the seat instead of an
  archer and a man-at-arms; the seat has three men-at-arms and five to
  fifteen archers more than elsewhere. Easy has the numbers it had. Who follows the scout now wins 53 of 128 on Normal
  and 71 on Hard instead of 42 and 47 of 64, who plans 100 and 88; Easy was won 32 times of 32 by everybody. The owner decides whether a march
  without a plan should be won more often than that. Recommended to leave the numbers until somebody has played a march by hand.
- **Q61.i28** May the seat ask for the tower, too (Q56.i27)? Interim: no. Tried on seats of their own: mail for the party on the
  bridge, at any strength, changed nothing; on a hill the longer bridge of a seasoned crew reached the wall and the storm still
  failed (2 of 7 on Normal, none of 7 on Hard). What decides a storm is how many wait at the bridge, so how long stones have
  worked before, and hardly who pushes the tower. So a tower's crew is still worth less than the others: it opens castles on
  the way. Recommended to give it something of its own only when towers are looked at anyway.
- **Q62.i28** What has the scout learned (Q49.i24, Q53.i26)? Interim: it counts people for water, for engines that rake a tower
  and for every slope, and says so for cramped walls and for a gate with more blows than the day holds. A way into the seat that looked fair or inviting was taken by
  265 of 305 companies on marches 6101 to 6164 (145 of 169 before), one that looked hard by 57 of 273. How likely a
  castle on the way is to fall was fitted to some 1200 sieges of these marches: it had said one in two of gates that fell nine
  times in ten. Recommended to keep, and to measure again after every change to garrison or engines.
- **Q63.i28** How well does the scripted gunner play? Interim: better than before, so numbers from before this change are not
  comparable with later ones. It throws lower at a wall (at two fifths of its height instead of over the half: 28 of 40
  ordinary walls instead of 14), keeps half as many stones again as the scout asks for before it throws any at engines, and
  sends the ram while 150 seconds of the day are left: before, trained rams on Hard lost half of such seats, nearly all
  at dusk and with most of their people standing. The length of the day (Q38) is unchanged. Recommended to keep one gunner for all measuring.
- **Q64.i28** Does planning beat every habit on every difficulty (Q58.i28)? Interim: no. Over both difficulties each habit won
  little more than half of the marches, but on each one of them keeps up. On marches 5901 to 5964 and 6101 to 6164, always the
  easiest castle won 84 of 128 on Hard, training the asked crew 88; always the hardest won 88 on Normal, training it 100. On
  Normal the castle that teaches the asked crew mostly looks the harder one of the two, on Hard the easier. Recommended as the
  next step, not tried: draw for every pair which of the two looks harder, so that neither habit leads to the right crew.
- **Q65.i33** By which rules does no habit keep up with a plan (D11.i30, answers Q64.i28)? Interim: a habit won as often as
  it trained the crew the seat asks for by accident, and that hung on which castle it went to: on Normal the castle that
  suits the ram's crew mostly looked the harder of the two, on Hard the easier. Now it looks harder on half of the marches
  and easier on the others, to whoever comes there without that crew. That alone was not enough (thrown for with dice, not
  played: planning won 40 of 64 marches, the habits 19 to 34, because on every other march a habit is right). So where the
  seat asks for the ram, the castle that suits its crew has a low wall beside the gate, which looks easier, and who comes in
  by that has taught the trebuchet's crew. Played on marches 6165 to 6228, which nothing was tuned on, 64 for each
  difficulty, under the old rules and the new: on Normal who trains that crew won 52 and then 50, who follows the map 36 and
  54, the habits: the scout 29 and 25, always the easiest 32 and 24, always the hardest 39 and 21, another crew 27 and 19, 20
  and 19. On Hard: 46 and 37, 37 and 46, and the habits 35 and 13, 37 and 14, 17 and 15, 19 and 10, 19 and 12. Recommended to
  keep.
- **Q66.i33** What makes a castle no work for the crew the seat asks for (D12.i30, Q59.i28)? Interim: high walls against the
  trebuchet's, and against the ram's a gate bound with iron. Before, the ram opened nearly every plain gate on the way, so
  the castle that gives six taught its crew as well. Where the seat asks for the trebuchet, the harder castle of the two has
  such a gate on the later legs, because a ram's crew that has learned finds every plain one alike. Recommended to keep.
- **Q67.i33** What makes a castle one for the ram's crew to learn on? Interim: doors as light as a weak gate's, and on Hard
  five archers fewer. With all of them a ram that no stone helps, with a green crew, took 7 of 14 such gates on Hard, and
  planners won 2 of 20 marches there; with five fewer it took 12 of 15. The odds on the map did not change by it, so on Hard
  the scout's word was too good for a ram without help and may still be. At the seat its word held as often as before: what
  it called fair or inviting fell to 268 of 321 companies, under the old rules to 354 of 424 on the same marches. Recommended
  to keep, and to have the scout tell a ram with help from one without.
- **Q68.i33** Which crew does the first castle teach (Q58.i28)? Interim: of the trebuchet's and the ram's always the one the
  seat does not ask for; before it was sometimes the tower's. It is the gentlest of nine drawn instead of three, or on Hard
  more marches would end there than before. Recommended to keep.
- **Q69.i33** What does the map advise (Q52.i26)? Interim: it judges the seat only by the crew it asks for, and counts that
  others from the camp take the places of the ram's people who fall and learn it, too. Before, it had good hopes for a tower
  at the seat that looked just hard, and held a green ram's crew for too few to learn: it sent companies there with the wrong
  crew. Recommended to keep.
- **Q70.i33** How does one see which castle is the right one now? Interim: a line on its card. It says whether there is work
  for the seat's crew, that a stone through a low wall would teach the wrong one, and once the crew knows all, that it has no
  more to learn. Recommended to keep, and to watch whether a person reads it: nobody has yet.
- **Q71.i33** Has this changed how hard Normal and Hard are for who plans (D14.i30, Q60.i28)? Interim: about as hard as
  before. On the same 64 marches a difficulty, both planners together won 88 of 128 before and 104 now on Normal, 83 and 83
  on Hard. On Normal who follows the map wins more often, because the map no longer sends companies to the seat with the
  wrong crew; on Hard who only trains the crew won 37 instead of 46, which may be chance. Who has no plan now loses most
  marches on both. Recommended to leave the numbers until the owner has played.
- **Q72.i33** Is there a choice left for who has understood the seat? Interim: little until its crew has learned: who always
  goes where that crew has work won about as many as who follows the map. After that the other castle's gift can be worth
  more, and so can leaving a castle. Recommended to look at this next, after a person has played: a castle should sometimes
  be worth a detour before the crew is ready.
- **Q73.i33** Does it hold for both crews? Interim: less clearly where the seat asks for the trebuchet's crew. On marches
  6165 to 6228 with the ram asked for, planners won 97 of 140 and the three habits 18 of 210; with the trebuchet, planners 90
  of 116 and the habits 94 of 174, and on Hard always the hardest won 14 of 29 against 18 and 20. A low wall is at once what
  looks easy and what teaches that crew, and one lesson out of three is mostly enough. Recommended to look for a bait there
  as well, such as a gate that looks easier than the low wall, after a person has played.
- **Q74.i36** What makes "always the castle with work for the seat's crew" lose (D11.i30, answers Q72.i33)? Interim: before
  the second or the third castle, which by the draw, that castle is held like the seat: for the ram many archers over the
  gate, for the trebuchet high walls cramped with iron and a gate no ram breaks. A crew that has learned nothing is beaten
  there; one that has taken a castle may do it with enough people or stones. The card says what is short, and which castle
  can be had now. On marches 6229 to 6484, which nothing was tuned on, that habit won 117 of 256 on Normal and 70 of 256 on
  Hard, the two planners 172 and 179, 153 and 158. Under the old rules it had won as many as they (6229 to 6356: 188 of 256
  on both difficulties together against 183 and 187). Recommended to keep.
- **Q75.i36** What does it cost to leave a castle behind (Q47.i24)? Interim: four archers of it go to the seat instead of
  two, the fields around it give one stone instead of three, and the map counts that in its advice. With two archers,
  whoever knew the ram walked away from the castle that is too much and won as often as who had taken the other one (Hard,
  marches 6165 to 6228, held before the third castle: 11 of 18 against 8). Recommended to keep.
- **Q76.i36** How many stones does a taken castle leave (Q45.i24)? Interim: six, broken or whole; before, eight and five.
  With eight and three from the fields the wagons were always full, and no stone that was thrown mattered. With five and
  five on Hard planners came to walls that ask for seven with five to eight. Recommended to keep.
- **Q77.i36** Does the castle with work look easier or harder than the other (D11.i30, Q65.i33)? Interim: where the seat
  asks for the ram once each on Normal, and mostly easier on Hard, where the low wall beside the gate leads astray. Where it
  asks for the trebuchet always harder: a low wall that looks easy teaches that crew without anybody meaning to, and always
  the easiest castle won as often as a plan that way. Going always to the harder one does not help either, because once it
  is too much. The bait of Q73.i33, a gate that looks easier than the low wall, would not work: the stones that cover a ram
  open such a wall first (29 of 41 on Hard). Recommended to keep.
- **Q78.i36** How gentle is the first castle where the seat asks for the trebuchet? Interim: light doors, and on Normal
  three archers fewer, on Hard five. The ram took 39 of 63 of them on Normal, and nobody chose to go there. Recommended to
  keep.
- **Q79.i36** What does the map advise (Q69.i33)? Interim: as before the way with the best hopes for the seat, but what a
  castle teaches now hangs on whether there are the people or the stones for it, a defeat costs what 331 beaten sieges cost,
  and a seat's wall is judged by how often crews of each skill opened one. Recommended to keep.
- **Q80.i36** Is the scout's word right (Q62.i28)? Interim: yes, as often as before. On marches 6229 to 6356 the seat fell
  to 358 of 399 companies it had looked fair or inviting to, under the old rules to 491 of 570 (the same three players). To
  a crew that has taken one castle it promises too much: with all ten players counted, a seat's wall that looked fair or
  inviting fell to 83 of 118 of them, to veterans 219 of 240. High walls cramped with iron looked too easy (seasoned crews
  on Normal opened 2 of 11 that looked just fair), so every stone beyond ten counts twice there. Recommended to keep.
- **Q81.i36** Has this changed how hard Normal and Hard are for who plans (D14.i30, Q71.i33)? Interim: a little harder. On
  the same marches 6229 to 6356, 128 a difficulty, who trains the asked crew won 95 on Normal before and 90 now, 88 and 77
  on Hard; who follows the map 103 and 95, 84 and 80. That "follows the map" rose from 36 to 54 of 64 on Normal with #33 was
  the map's better advice, and it has stayed there: about three marches in four. Nothing was tuned to take that back, since
  the numbers wait for the owner. To decide after playing: whether three in four is right for Normal and three in five for
  Hard. Recommended to leave both until then.
- **Q82.i36** Is there a habit left that keeps up? Interim: none, but one is close. On marches 6229 to 6484 both planners
  won more than every habit, on Normal and Hard, for both crews. The smallest lead is on Normal where the seat asks for the
  ram: always the castle with work won 66 of 139 there, the planners 80 and 85. When the castle that is too much comes
  before the third castle, that habit has had its first lesson and loses little by it (41 of 64 against 43 and 44). The
  strongest habit elsewhere is first the other castle and then always the work, 110 of 256 on Normal and 98 on Hard.
  Recommended to keep, and to look next at what a second lesson should cost.
- **Q83.i37** What should a second lesson cost where the seat asks for the ram (D11.i30, answers Q82.i36)? Interim: nothing is
  taken from who gets it, but it is worth little and the way to it is harder. One lesson, screens around the ram, is all
  the seat's gate asks for; the map says when the crew knows enough. Until then the castles with work take turns: one
  lighter gate, one held like the seat, by the draw which comes first. On marches 6741 to 6996 "always the work" won 56 of
  137 on Normal and 46 of 137 on Hard there, the two planners 114 and 108, 97 and 102; under the old rules 69 against 104
  and 103, 57 against 85 and 79. Recommended to keep.
- **Q84.i37** What does the seat's gate ask for on Normal? Interim: 21 or 25 archers, all marksmen, whose shots spread less
  and follow sooner by a quarter; the map says so. With ordinary archers there 45 of 47 seats fell to a seasoned crew of 18 as well
  as of 25, and what a march had cost in people did not matter. Recommended to keep; whether "marksmen" is a word a
  player acts on is for a person to say.
- **Q85.i37** Has this changed how hard Normal and Hard are for who plans (D14.i30, Q81.i36)? Interim: about as hard as
  before milestone 11. On the same marches 6741 to 6996, 256 a difficulty, who trains the asked crew won 197 on Normal
  before milestone 11, 189 with it and 209 now, on Hard 169, 166 and 182; who follows the map 212, 193 and 205, on Hard 174,
  165 and 187. Two differences to before milestone 11 may be more than chance: who trains the ram's crew on Normal wins
  more (114 of 137 against 100), and who follows the map to a wall on Normal less (97 of 119 against 106). Recommended to
  leave the numbers until the owner has played.
- **Q86.i37** Is the scout's word right to a crew that has learned once (answers Q80.i36)? Interim: about as right as to a
  veteran one. A seat's wall that looked fair to a crew that has taken one castle fell to 124 of 140 of them, to veterans 346 of
  408 (marches 6741 to 6996, all ten players); under the old rules, with four players, to 63 of 96 and 220 of 258. With
  the same four it is 19 of 24 now and 248 of 287. The word is stricter to them, so most such walls look hard, and
  132 of 294 of those fell all the same. At a gate the word was too strict and asks for fewer people now.
  Recommended to keep.
- **Q87.i37** What does the map advise (Q79.i36)? Interim: only ways in that are likelier than not. It had sent companies to
  gates they could not take, because a defeat seemed to cost no stones; it counts them now, and which castles to come are held
  like the seat. Recommended to keep.
- **Q88.i37** What does it cost to break a castle's walls (Q76.i36)? Interim: two stones: whole walls leave eight, broken ones
  six. With six from both, companies that had learned at a gate first came to walls that ask for eight with six.
  Recommended to keep.
- **Q89.i37** Is there a habit left that keeps up (Q82.i36)? Interim: none. On marches 6741 to 6996 both planners beat every
  one of eight habits, on Normal and Hard, for both crews, by more than chance on the same marches (sign test, worst of 64
  comparisons p = 0.0001). The closest is first the other castle and then always the work where the seat asks for the
  trebuchet: 73 of 119 on Normal against 95 and 97, 56 of 119 on Hard against 85 and 85. Recommended to keep.
- **Q90.i37** May the scripted player play better between two milestones (Q63.i28)? Interim: yes, where it plays against
  what it knows. It sent a ram's wounded crew back out while others sat fit in the camp, and threw stones until dusk with the ram
  waiting. This made all players better, "always the work" most, so old and new rules were compared with the same
  hand. Recommended to keep comparing that way.
- **Q91.i43** May the scout's words be true although habits win more by them (D11.i30, D14.i30)? Interim: undecided, and this
  change waits for it. Castles, garrisons and rules are as before: players who read a castle by the old measure play the same
  marches siege by siege. But who reads the truer word goes in by better ways. On marches 7125 to 7252, 128 a difficulty, who
  plans won 99 on Normal before and 103 after, on Hard 88 and 86, who trains the asked crew 102 and 104, 86 and 87. Of the
  habits, first the other castle and then always the work went from 66 to 82 and from 45 to 62, always the easiest on Hard from
  22 to 46, who trains one wrong crew there from 24 to 47. Every habit still loses to both planners by more than chance (the
  closest, on Normal, p = 0.0008), but the smallest lead shrank from 33 marches to 21 on Normal and from 41 to 24 on Hard.
  Recommended to take the true words, to change no number for it, and to look at the habits' share once the owner has played.
  Answered by D16.i43: the true words go live as they are.
- **Q92.i43** What does each of the scout's words mean (Q80.i36, Q86.i37)? Interim: how often such a way in falls to a company
  that goes there and is led sensibly: inviting nine times in ten or more, fair seven to nine, doubtful four to seven, hard one to
  four, hopeless less than one. Before there were three words without a share: of the gates called
  hard 56 of 118 fell to crews that had learned, of the seats' walls to go over with a tower 14 of 325. Recommended to keep; whether five words are too many is for a person to say.
- **Q93.i43** Which sieges count for a word? Interim: those the way in itself decided. A castle that fell by another way first,
  mostly a low wall under stones meant to cover the ram, is left out, for it says nothing about the gate. Recommended to keep.
- **Q94.i43** May the scout have two measures? Interim: yes. Castles are still drawn by what a way takes, the words go by how
  often such ways fell. One measure for both would be simpler and would draw every march anew. By the words the castle with
  work for the trebuchet no longer looks harder than the other nearly always, which is part of why habits gain.
  Recommended to keep until marches are drawn anew for another reason.
- **Q95.i43** What does the scout say of a gate no ram breaks? Interim: what sieges show. A garrison under stones with a ram at its
  doors often gives up: 409 of 1146 such gates fell, though the scout had called every one hard, so some now look doubtful or fair.
  At castles held like the seat that is a way around the trebuchet. Recommended to keep the word true, and to decide after
  playing whether a garrison should give up behind such a gate.
- **Q96.i43** Are the words right for castles outside a march, too? Interim: for gates and towers mostly, for thick walls they
  promise too little. To green crews 45 of 84 walls that looked hard on Normal fell, and 16 of 88 hopeless ones on Hard
  (castles 3251 to 3400). Recommended to give those walls odds of their own with the next change to the scout.
- **Q97.i43** Is Easy too easy? Interim: nothing was changed. On marches 7125 to 7252 thirteen of fifteen players won at least 126
  of 128, among them who always takes the first castle with ram and stones, whatever the map says; the ram alone won 113, the tower alone 105. No rule for
  the seat on Normal and Hard has come to Easy: its seat asks for no crew and has no marksmen. Recommended to leave it, if Easy is meant
  for who only wants to knock walls down; otherwise a seat with a few more men-at-arms would be the first thing to try.
