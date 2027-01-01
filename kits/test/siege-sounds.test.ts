// Siege's sounds (kits/siege-sounds.md): that each recording is pinned, and a real build with FFmpeg.
import test from "node:test";
import { SIEGE_SOUNDS } from "../siege-sounds.ts";
import { assertBundleBuild, assertRecipeCatalog, buildSkipReason } from "../../../asset-tooling/test/sound-bundle-checks.ts";

test("each cue has its own name, and each recording is pinned", () => assertRecipeCatalog(SIEGE_SOUNDS));

test("the build packs a verified, repeatable bundle", { skip: await buildSkipReason(SIEGE_SOUNDS), timeout: 300_000 }, async () => {
  await assertBundleBuild(SIEGE_SOUNDS);
});
