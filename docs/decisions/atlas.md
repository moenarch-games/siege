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

## Questions

- **Q1** What wins a siege? Interim: a gap at least 2.4 m wide whose stones and rubble are no higher
  than 1.9 m, held for a second, or the fallen banner.
- **Q2** How many tries? Interim: eight stones, and a lost siege starts over with the same settings.
- **Q3** How does the player aim? Interim: four settings in real units (heading, counterweight, sling,
  release), with the traces of the last two shots and no preview of the next one.
- **Q4** How soon should a wall fall? Interim: a well-aimed heavy stone breaks a few blocks and cracks
  their neighbours; a good player needs two to six stones.
- **Q5** How is the game controlled? Interim: as in the README's table; keys cannot be rebound and there
  is no gamepad.
- **Q6** Should broken castles stay as they fell between sieges, as in a campaign? Interim: every siege
  starts with a whole wall.
- **Q7** Do the defenders act? Interim: nobody is on the field; the wall only stands there.
- **Q8** What does the game look like? Interim: naturalistic stone and timber in afternoon light, all of
  it generated, until asset-tooling has a kit.
