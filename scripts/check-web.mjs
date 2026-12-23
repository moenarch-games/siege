// Opens the built page (or --url) in headless Chromium, aims with the mouse and the keyboard,
// looses a stone and waits for it to come down, then saves pictures.
//
//   scripts/build-web.sh && node scripts/check-web.mjs OUT [--url URL] [--renderer webgl2]
//
// Needs Playwright: `npm install --no-save playwright`, or its path in PLAYWRIGHT. Chromium draws
// with its software renderer, a second or more a frame: this takes some minutes and shows that the
// page loads, draws and plays, not how fast.
import { createServer } from "node:http";
import { mkdir, readFile } from "node:fs/promises";
import path from "node:path";

const { chromium } = await import(process.env.PLAYWRIGHT ?? "playwright");
const [out, ...rest] = process.argv.slice(2);
const option = (name) => (rest.includes(name) ? rest[rest.indexOf(name) + 1] : undefined);
if (!out) {
  console.error("usage: node scripts/check-web.mjs OUT [--url URL] [--renderer webgl2]");
  process.exit(2);
}
await mkdir(out, { recursive: true });

const root = path.resolve(import.meta.dirname, "../web/dist");
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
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
const renderer = option("--renderer") ?? "webgl2";
if (renderer) url += `?renderer=${renderer}`;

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
const until = async (what, test, seconds = 120) => {
  const end = Date.now() + seconds * 1000;
  for (;;) {
    const now = await state().catch(() => null);
    if (now && test(now)) return now;
    const failed = await page.locator("body[data-failed] #note").textContent({ timeout: 100 }).catch(() => null);
    if (failed) throw new Error(failed);
    if (Date.now() > end) throw new Error(`timed out: ${what}; ${JSON.stringify(now)}`);
    await page.waitForTimeout(250);
  }
};
const picture = (name) => page.screenshot({ path: path.join(out, `${name}.png`), timeout: 120_000 });

try {
  const start = Date.now();
  await page.goto(url);
  const loaded = await until("the first frames", (s) => s.ticks > 5);
  console.log(`loaded in ${Date.now() - start} ms:`, JSON.stringify(loaded));
  await picture("loaded");
  // The shot that opens the wall soonest: 2° right, 12 t, a 5 m sling, release at 30°.
  const { settings } = loaded;
  await page.mouse.click(500, 300);
  const turn = async (name, key, times) => {
    for (let i = 0; i < times; i++) await page.keyboard.press(key, { delay: 20 });
    console.log(name, JSON.stringify((await until(name, () => true)).settings));
  };
  // The heading's + button.
  for (let i = 0; i < 4; i++) await page.mouse.click(229, 333, { delay: 20 });
  await page.keyboard.press("ArrowDown");
  await turn("counterweight", "ArrowRight", 20);
  await page.keyboard.press("ArrowDown");
  await turn("sling", "ArrowLeft", 10);
  const aimed = await until("the settings", (s) => s.settings.Heading === 2 && s.settings.Counterweight === 12 && Math.abs(s.settings.Sling - 5) < 0.01);
  if (JSON.stringify(aimed.settings) === JSON.stringify(settings)) throw new Error("no setting turned");
  await page.mouse.click(133, 497);
  await until("the loosing", (s) => s.shots === 1);
  const from = await state();
  const clock = Date.now();
  await until("the hit", (s) => s.broken > 0, 240);
  await picture("struck");
  const next = await until("the next stone", (s) => s.engine === "Ready", 240);
  const speed = (next.ticks - from.ticks) / 60 / ((Date.now() - clock) / 1000);
  console.log(`played at ${speed.toFixed(2)} of real time:`, JSON.stringify(next));
  await picture("after");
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
