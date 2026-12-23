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
