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
  battlements; what a breach shows is rubble. Ground, grass, trees and ropes are built in code. Whether it
  reads as stonework is the owner's to say. Recommended next: a second pass on trees and hills.
- **Q9** Where do the models live? Interpretation of D5, open to correction: asset-tooling builds the
  `siege-castle` kit with Blender (asset-tooling#1357) and Siege pins a release of it, takes the sizes and
  weights of the pieces from it, and draws stand-ins built in code when it is missing. Recommended.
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
