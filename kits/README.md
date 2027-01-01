# The models

What Siege shows from Blender is made here, and only Siege uses it.

| Kit | What it is | Built by |
| --- | --- | --- |
| [`siege-garrison`](siege-garrison.md) | the defenders, the besiegers' crews, and what they have around them | `siege-garrison.ts` |
| [`siege-tower`](siege-tower.md) | the siege tower, its party, and what a garrison burns it with | `siege-tower.ts` |
| [`siege-field`](siege-field.md) | woods, undergrowth, rocks, water plants, the ground, the camp, and how people move | `siege-field.ts` |
| [`siege-sounds`](siege-sounds.md) | what the siege sounds like: recordings, not from Blender | `siege-sounds.ts` |

The recipes are in `recipes/`, the finished models in `../assets/kits/<name>`. Nobody needs Blender to build or play the game.

## Changing a model

[asset-tooling](https://github.com/moritzbrantner/asset-tooling) is the tool: a checkout beside this repository, with `bun install` done, Blender (`mise run setup:blender` there) and KTX-Software's `ktx`.

```sh
ASSET_TOOLING_BLENDER=<blender> bun kits/siege-garrison.ts
```

That builds in `target/kits/siege-garrison`, checks what the kit may cost, and writes `assets/kits/siege-garrison`. Commit the recipe and the models together. Files there are named by their contents, so a changed piece adds only itself. Do not commit pictures of the models.

`ASSET_TOOLING_BLENDER=<blender> bun test kits/test/<name>.test.ts` builds a kit and checks it. CI does not run it.

`siege-field` takes the people's limbs from `siege-garrison`, and plants, rocks, ground and movements from asset-tooling's published kits. `lineage.json` beside the models names what they were built from. The recipes `wasteland_kit.py`, `wasteland_atlas.py`, `crypt_halls.py` and `crypt_undead.py` are copies from other games' kits, used here for their shapes and paint.

The castle itself, `siege-castle`, is not here: Medieval uses it too, so it is a shared kit, in [kit-places](https://github.com/moenarch-games/kit-places).
