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

## Questions

- **Q1** What wins a siege? Interim: a gap at least 2.4 m wide whose stones and rubble are no higher
  than 1.9 m, held for a second, or the fallen banner.
- **Q2** How many tries? Interim (since the generated castles): six to fourteen stones, more for higher
  walls and tougher stone, about twice what the scripted gunner needs; a lost siege starts over at the
  same castle with the same settings.
- **Q3** How does the player aim? Interim: four settings in real units (heading, counterweight, sling,
  release), with the traces of the last two shots and no preview of the next one.
- **Q4** How soon should a wall fall? Interim: a well-aimed heavy stone breaks a few blocks and cracks
  their neighbours; a good player needs two to six stones.
- **Q5** How is the game controlled? Interim: as in the README's table; keys cannot be rebound and there
  is no gamepad.
- **Q6** Should broken castles stay as they fell between sieges, as in a campaign? Interim: every siege
  starts with a whole castle.
- **Q7** Do the defenders act? Interim: nobody is on the field; the castle only stands there.
- **Q8** What does the game look like? Interim (since the castle kit): naturalistic worn stone, brick and
  oak in afternoon light, modelled in Blender; ground, trees and ropes are still built in code.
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
- **Q12** May the player choose the castle? Interim: any seed can be entered or drawn anew, and all are
  about as hard for their stones. Recommended next: a difficulty choice that limits which castles come up.
- **Q13** Where may the trebuchet stand? Interim: one place 66 m before each side of the castle, chosen
  between shots for free; every place faces a wall or the gate. Recommended to keep fixed places until
  there are several engines to set up, and then let the player drag them within a zone.
- **Q14** Is the gate a way in for stones too? Interim: yes, its doors break after three or so good hits
  and an open gate wins. Recommended to make them tougher when the ram, whose target they are, arrives.
- **Q15** May a stone bring the banner down by hitting it? Interim: yes, a lucky or a patient shot over
  the wall can win with one stone and an unbroken castle. Recommended: the banner should only count once
  the tower it stands on has come down.
