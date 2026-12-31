// Opens the built page (or --url) in headless Chromium with the castle of --seed, aims with the
// mouse and the keyboard, looses a stone and waits for the next to be loaded, brings the ram up
// and strikes the gate with it, asks for a new castle. Then has the gunner of the checks besiege a
// defended castle to its end, and send a siege tower up to another until its party is on the wall; and
// goes on a march to the choice after its first castle, and finds it again after a reload.
// Saves pictures on the way.
//
//   scripts/build-web.sh && node scripts/check-web.mjs OUT [--url URL] [--renderer webgl2] [--seed 301]
//
// Needs Playwright: `npm install --no-save playwright`, or its path in PLAYWRIGHT. Chromium draws
// with its software renderer, a second or more a frame: this takes some minutes and shows that the
// page loads, draws and plays, not how fast. The page is told to play as many ticks a frame as the
// frame took, and a step fails when the siege stands still or has played long past when the step
// should have come, never because the machine is slow.
import { createServer } from "node:http";
import { mkdir, readFile } from "node:fs/promises";
import path from "node:path";

const { chromium } = await import(process.env.PLAYWRIGHT ?? "playwright");
const [out, ...rest] = process.argv.slice(2);
const option = (name) => (rest.includes(name) ? rest[rest.indexOf(name) + 1] : undefined);
if (!out) {
  console.error("usage: node scripts/check-web.mjs OUT [--url URL] [--renderer webgl2] [--seed 301]");
  process.exit(2);
}
await mkdir(out, { recursive: true });

const root = path.resolve(import.meta.dirname, "../web/dist");
const types = { ".css": "text/css", ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
const server = createServer(async (request, response) => {
  const name = new URL(request.url, "http://localhost").pathname;
  const file = path.join(root, name === "/" ? "index.html" : name);
  const body = file.startsWith(root + path.sep) && (await readFile(file).catch(() => null));
  if (!body) return response.writeHead(404).end();
  response.writeHead(200, { "content-type": types[path.extname(file)] ?? "application/octet-stream" });
  response.end(body);
});
let url = option("--url");
if (!url) {
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  url = `http://127.0.0.1:${server.address().port}/`;
}
// One without water before its gate.
const seed = Number(option("--seed") ?? 301);
url += `?renderer=${option("--renderer") ?? "webgl2"}&seed=${seed}&difficulty=easy&catchup=240`;
// A gentle garrison, so that the ram's crew lives to strike; the siege at the end is a Normal one.

const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const page = await browser.newPage({ viewport: { width: 960, height: 540 } });
const problems = [];
page.on("console", (m) => {
  console.log(`[${m.type()}] ${m.text()}`);
  if (m.type() === "error") problems.push(m.text());
});
page.on("pageerror", (error) => {
  if (!String(error).includes("Using exceptions for control flow")) problems.push(String(error));
});
page.on("requestfailed", (request) => problems.push(`failed: ${request.url()}`));
page.on("response", (r) => r.status() >= 400 && problems.push(`${r.status()}: ${r.url()}`));

const state = () => page.evaluate(() => JSON.parse(window.siege ?? "null"));
// Waits for `test` for as long as the siege goes on: `played` is how many seconds of the game the step
// may take, and STILL how long the game may stand still.
const STILL = 180_000;
// Wait for the new document, then let each scene's own readiness check cover loading.
// The split host's load event also waits for both game frames on the software renderer.
const navigate = (to) => page.goto(to, { waitUntil: "domcontentloaded", timeout: STILL });
const until = async (what, test, played = 30) => {
  let [from, last, moved] = [null, -1, Date.now()];
  for (;;) {
    const now = await state().catch(() => null);
    if (now && test(now)) return now;
    if (now && now.ticks !== last) {
      from ??= now.ticks;
      [last, moved] = [now.ticks, Date.now()];
      if (now.ticks < from) from = now.ticks;
    }
    const failed = await page.locator("body[data-failed] #note").textContent({ timeout: 100 }).catch(() => null);
    if (failed) throw new Error(failed);
    const describe = () => `${what}; ${JSON.stringify({ ...now, buttons: undefined })}`;
    if (Date.now() - moved > STILL) throw new Error(`the siege stands still: ${describe()}`);
    if (from !== null && last - from > played * 60) throw new Error(`did not come: ${describe()}`);
    await page.waitForTimeout(250);
  }
};
const picture = (name) => page.screenshot({ path: path.join(out, `${name}.png`), timeout: 120_000 });

try {
  const start = Date.now();
  await navigate(url);
  const loaded = await until("the first frames", (s) => s.ticks > 5);
  console.log(`loaded in ${Date.now() - start} ms:`, JSON.stringify(loaded));
  await picture("loaded");
  if (loaded.seed !== seed) throw new Error(`asked for castle ${seed}, got ${loaded.seed}`);
  const press = async (button) => {
    const at = (await state()).buttons[button];
    if (!at) throw new Error(`no button ${button}`);
    await page.mouse.click(...at, { delay: 20 });
  };
  const { settings } = loaded;
  for (let i = 0; i < 2; i++) await press("Turn(0, 1)");
  await until("the heading", (s) => s.settings.Heading !== settings.Heading);
  await page.keyboard.press("ArrowDown");
  for (let i = 0; i < 4; i++) await page.keyboard.press("ArrowRight", { delay: 20 });
  await until("the counterweight", (s) => s.settings.Counterweight > settings.Counterweight);
  await press("Act");
  await until("the loosing", (s) => s.shots === 1);
  const from = await state();
  const clock = Date.now();
  const next = await until("the next stone", (s) => s.shots === 1 && s.engine === "Ready", 90);
  const speed = (next.ticks - from.ticks) / 60 / ((Date.now() - clock) / 1000);
  console.log(`played at ${speed.toFixed(2)} of real time:`, JSON.stringify(next));
  await picture("after");
  await press("Engine(1)");
  await until("the ram's panel", (s) => s.chosen === 1);
  await press("Act");
  await until("the ram on its way", (s) => s.ram.state === "Rolling");
  const drawn = await until("the ram at the gate", (s) => s.ram.state === "Ready", 120);
  await picture("ram");
  const held = drawn.gate;
  await press("Act");
  const struck = await until("the ram's blow", (s) => s.blows > drawn.blows && s.gate < held);
  console.log(`the gate held ${held.toFixed(2)}, then ${struck.gate.toFixed(2)}`);
  await picture("rammed");
  await press("NewCastle");
  const another = await until("another castle", (s) => s.seed !== seed && s.ticks > 5);
  console.log("another castle:", JSON.stringify({ ...another, buttons: undefined }));
  await picture("another");

  // A whole siege, played by the gunner of the checks: the garrison shoots, a stone takes some of
  // its people off the walls, and it comes to an end.
  await navigate(url.replace(`seed=${seed}`, "seed=101").replace("easy", "normal") + "&plan=both");
  await until("arrows in the air", (s) => s.seed === 101 && s.garrison.up > 0 && s.arrows > 0, 60);
  await picture("shot-at");
  const hit = await until("a stone among the garrison", (s) => s.garrison.up < s.garrison.whole, 120);
  console.log(`${hit.garrison.up} of ${hit.garrison.whole} left after ${hit.shots} stones`);
  await picture("hit");
  const over = await until("the end of the siege", (s) => s.outcome !== "playing", 600);
  console.log("over:", JSON.stringify({ ...over, buttons: undefined }));
  await picture("over");

  // The siege tower alone against an Easy castle with level ground before a wall: it comes up to the wall and its party goes over.
  await navigate(url.replace(`seed=${seed}`, "seed=308") + "&plan=tower");
  await until("the tower", (s) => s.tower);
  await press("Engine(2)");
  await until("the tower's panel", (s) => s.chosen === 2);
  await press("Look(Engine)");
  await until("the tower on its way", (s) => s.tower.state === "Rolling" && s.tower.far < 30, 60);
  await picture("tower");
  await until("its bridge on the wall", (s) => s.tower.lands === "Well", 90);
  await picture("bridge");
  await until("somebody on the wall", (s) => s.tower.onTheWall > 0, 60);
  await picture("over-the-wall");

  // Water before a gate: the ram's crew lays a way across.
  await navigate(url.replace(`seed=${seed}`, "seed=308"));
  await until("a gate behind water", (s) => s.crossing?.length > 1);
  await press("Engine(1)");
  await until("the ram's panel again", (s) => s.chosen === 1);
  await press("Act");
  await press("Look(Engine)");
  await until("half a way across", (s) => s.crossing[1] > 0.4 && s.crossing[1] < 1, 120);
  await picture("water");

  // A march: its first castle, played by the gunner, then the choice between two; and it is still
  // there when the page is opened again.
  await navigate(url.replace(`seed=${seed}`, "campaign=5") + "&plan=read");
  const start5 = await until("the map of a march", (s) => s.march?.map && s.buttons["March(0)"]);
  if (start5.march.ahead.length !== 1) throw new Error("the first castle is no choice");
  await picture("march");
  await press("March(0)");
  await until("the first castle", (s) => !s.march.map && s.ticks > 5);
  const taken = await until("its end", (s) => s.march.past.length === 1, 500);
  await until("the way on", (s) => s.buttons.MarchOn);
  await picture("march-taken");
  await press("MarchOn");
  const choice = await until("the choice", (s) => s.march.map && s.march.ahead.length === 2);
  console.log("on the march:", JSON.stringify(choice.march));
  if (choice.march.people > start5.march.people && !taken.march.past[0][1]) throw new Error("a lost siege gave people");
  await picture("choice");
  await press("March(1)");
  await until("the castle chosen", (s) => !s.march.map && s.castle === choice.march.ahead[1] && s.ticks > 5);
  await navigate(page.url());
  const back = await until("the march again", (s) => s.march && s.castle === choice.march.ahead[1] && s.ticks > 5);
  if (back.march.people !== choice.march.people) throw new Error("the march was not kept");
  await press("Raise");
  await until("being asked back", (s) => s.buttons.Raise);
  await page.waitForTimeout(500);
  await press("Raise");
  const left = await until("the castle left behind", (s) => s.march.map && s.march.past.length === 2);
  if (left.march.past[1][1]) throw new Error("a castle left counts as taken");
  await press("Campaign");
  await until("a castle of its own again", (s) => !s.march);

  // On a march to a seat that asks for a crew the map says of each castle whether it has work for that crew.
  // Before the first choice of this one that work is too much for whoever has not learned it.
  const asks = new URL(url);
  asks.searchParams.delete("seed");
  asks.searchParams.set("campaign", "6178");
  asks.searchParams.set("difficulty", "normal");
  await navigate(asks.href);
  await until("a march to a seat that asks for a crew", (s) => s.march?.map && s.buttons["March(0)"]);
  await picture("march-normal");
  await press("March(0)");
  await until("its first castle", (s) => !s.march.map && s.ticks > 5);
  await press("Raise");
  await until("being asked back", (s) => s.buttons.Raise);
  await page.waitForTimeout(500);
  await press("Raise");
  await until("the choice on it", (s) => s.march.map && s.march.ahead.length === 2);
  await picture("choice-normal");
  await press("Campaign");
  await until("a castle of its own once more", (s) => !s.march);

  // Two real clients on the same display. Pairing is covered against the real service upstream.
  await navigate(new URL("./split.html?renderer=webgl2&seed=3&difficulty=easy", page.url()).href);
  const startBoth = page.getByRole("button", { name: "Start together" });
  await startBoth.click({ timeout: STILL });
  const views = () => page.evaluate(() => Array.from(document.querySelectorAll("iframe"),
    frame => JSON.parse(frame.contentWindow.siege)));
  const both = await views();
  if (both.length !== 2 || both[0].seed !== both[1].seed) throw new Error("split scenarios differ");
  await page.keyboard.press("Space");
  await page.keyboard.press("KeyK");
  await page.waitForFunction(() => {
    const [one, two] = Array.from(document.querySelectorAll("iframe"), frame => JSON.parse(frame.contentWindow.siege));
    return one.shots === 1 && two.chosen === 1;
  }, undefined, { timeout: STILL });
  const [one, two] = await views();
  if (two.shots !== 0 || one.chosen !== 0) throw new Error("split input crossed seats");
  await page.getByRole("button", { name: "Pause both" }).click({ timeout: STILL });
  await picture("split");
} catch (error) {
  problems.push(String(error));
  await picture("failed").catch(() => {});
} finally {
  await browser.close();
  server.close();
}
if (problems.length) {
  console.error("problems:\n" + problems.join("\n"));
  process.exit(1);
}
console.log("ok");
