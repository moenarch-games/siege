# Siege's sounds

Heavy timber, falling stone, bows and people.

`kits/siege-sounds.ts` builds them as a [sound bundle](https://github.com/moritzbrantner/asset-tooling/blob/main/docs/sound-bundles.md) from recordings that are all CC0, into `assets/kits/siege-sounds`:

```sh
bun kits/siege-sounds.ts   # needs FFmpeg and an asset-tooling checkout beside this repository, with `bun install` and `git lfs pull` done there
bun test kits/test/siege-sounds.test.ts
```

- **In the game.** The entry `siege-sounds.sound-manifest` is what game-audio's `SoundManifest::from_json` reads; the addresses of its clips count from the kit's folder. The game still plays its generated tones: the kit has their voice limits, cooldowns, jitter and attenuation, so that its manifest can take their place. A cue's name needs a dot, so some differ from the game's.
- **Mix.** The gains put each cue's loudest 100 ms about 3 dB under the tone it is for, or at 0 dB where a clip is too quiet for that. They were set by measurement. **Nobody has listened to them in the game yet.**
- **Sources.** Packs and single files from OpenGameArt, previews from Freesound, and Kenney's packs. asset-tooling's `src/sound-library.ts` has their addresses and authors, and the kit's descriptor names them for every clip.

## Clips

| Clip | ms | Gain | Sounds like | Source |
| --- | --- | --- | --- | --- |
| `engine.loosed.1` | 882 | -3 | timber creaking under load | Tree Creaking, 1.2–1.95 s (at 0.85×) + 100 CC0 metal and wood SFX — wood_squeak_01 (at 0.7×) |
| `engine.loosed.2` | 900 | -3 | timber creaking under load | Tree Creaking, 0.23–1 s (at 0.85×) + 100 CC0 metal and wood SFX — wood_squeak_02 (at 0.7×) |
| `engine.released.1` | 360 | -5 | a long, low whoosh | RPG Sound Pack — swing (at 0.45×) + 100 CC0 SFX #2 — sfx100v2_air_03 (at 0.6×) |
| `engine.released.2` | 376 | -5 | a long, low whoosh | RPG Sound Pack — swing3 (at 0.45×) + 100 CC0 SFX #2 — sfx100v2_air_03 (at 0.55×) |
| `engine.adjusted.1` | 120 | -10 | small wooden click | 80 CC0 RPG SFX — wood_01 |
| `engine.adjusted.2` | 120 | -10 | small wooden click | 80 CC0 RPG SFX — wood_02 |
| `stone.fell.1` | 450 | -5 | heavy thud with some grit | Impact Sounds — impactSoft_heavy_000 (at 0.65×) + 75 CC0 breaking / falling / hit sfx — bfh1_rock_falling_07 (at 0.7×) |
| `stone.fell.2` | 450 | -5 | heavy thud with some grit | Impact Sounds — impactSoft_heavy_001 (at 0.65×) + 75 CC0 breaking / falling / hit sfx — bfh1_rock_falling_04 (at 0.7×) |
| `stone.fell.3` | 450 | -5 | heavy thud with some grit | Impact Sounds — impactSoft_heavy_002 (at 0.65×) + 100 CC0 SFX #2 — sfx100v2_stones_03 (at 0.7×) |
| `stone.struck.1` | 1111 | 0 | deep crash with stone breaking away | Sci-Fi Sounds — explosionCrunch_000 (at 0.7×) + Impact Sounds — impactPunch_heavy_000 (at 0.5×) + 75 CC0 breaking / falling / hit sfx — bfh1_rock_breaking_02 (at 0.75×) |
| `stone.struck.2` | 1200 | 0 | deep crash with stone breaking away | Sci-Fi Sounds — explosionCrunch_001 (at 0.7×) + Impact Sounds — impactPunch_heavy_001 (at 0.5×) + 80 CC0 RPG SFX — stones_03 (at 0.75×) |
| `stone.struck.3` | 1200 | 0 | deep crash with stone breaking away | Sci-Fi Sounds — explosionCrunch_003 (at 0.7×) + Impact Sounds — impactPunch_heavy_002 (at 0.5×) + 80 CC0 RPG SFX — stones_02 (at 0.75×) |
| `block.broke.1` | 442 | 0 | stone cracking | 75 CC0 breaking / falling / hit sfx — bfh1_rock_breaking_03 |
| `block.broke.2` | 364 | 0 | stone cracking | 100 CC0 SFX #2 — sfx100v2_stones_01 |
| `block.broke.3` | 350 | 0 | stone cracking | 100 CC0 SFX #2 — sfx100v2_stones_02 |
| `block.broke.4` | 248 | 0 | stone cracking | 75 CC0 breaking / falling / hit sfx — bfh1_rock_falling_07 |
| `gate.rammed.1` | 689 | 0 | great wooden boom | Impact Sounds — impactWood_heavy_000 (at 0.45×) + 100 CC0 metal and wood SFX — wood_slam_01 (at 0.6×) |
| `gate.rammed.2` | 699 | 0 | great wooden boom | Impact Sounds — impactWood_heavy_001 (at 0.45×) + 100 CC0 metal and wood SFX — wood_slam_02 (at 0.6×) |
| `gate.rammed.3` | 646 | 0 | great wooden boom | Impact Sounds — impactWood_heavy_000 (at 0.5×) + 100 CC0 metal and wood SFX — wood_slam_03 (at 0.6×) |
| `gate.opened.1` | 1562 | 0 | timber splintering and falling, iron fittings clattering | Impact Sounds — impactWood_heavy_001 (at 0.4×) + 100 CC0 metal and wood SFX — wood_breaking_01 (at 0.7×) + 100 CC0 metal and wood SFX — wood_breaking_02 (at 0.6×) + 100 CC0 metal and wood SFX — wood_falling_05 (at 0.6×) + 100 CC0 metal and wood SFX — metal_falling_02 (at 0.8×) |
| `crew.heaved.1` | 384 | -11 | men grunting with effort | Male Grunt/Yelling sounds — 3grunt1 + Male Grunt/Yelling sounds — 1yell9 (at 0.95×) |
| `crew.heaved.2` | 450 | -11 | men grunting with effort | Male Grunt/Yelling sounds — 3yell4 + Male Grunt/Yelling sounds — 3grunt4 (at 0.9×) |
| `bow.shot.1` | 303 | -16 | bowstring | Battle Sound Effects — Bow |
| `bow.shot.2` | 272 | -16 | bowstring | Battle Sound Effects — Bow (at 1.12×) |
| `tower.shot.1` | 500 | 0 | heavy bow and the slam of its arms | Battle Sound Effects — Bow (at 0.55×) + 100 CC0 metal and wood SFX — wood_slam_04 (at 0.8×) |
| `person.hurt.1` | 491 | -17 | a man's short cry | Male Grunt/Yelling sounds — 3yell3 |
| `person.hurt.2` | 412 | -17 | a man's short cry | Male Grunt/Yelling sounds — 1yell1 |
| `person.hurt.3` | 432 | -17 | a man's short cry | Male Grunt/Yelling sounds — 2yell1 |
| `person.hurt.4` | 600 | -17 | a man's short cry | Male Grunt/Yelling sounds — yell7 |
| `garrison.mended.1` | 260 | -3 | mallet on wood | 100 CC0 metal and wood SFX — wood_hammer_01 |
| `garrison.mended.2` | 223 | -3 | mallet on wood | 100 CC0 metal and wood SFX — wood_hammer_02 |
| `siege.won.1` | 3300 | -10 | war horn | Their Coming (generic horn sound) |
| `siege.lost.1` | 3400 | -2 | war drums dying away | Horde War Drums loop, 0–3.6 s |
