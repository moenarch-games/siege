// Opens the built page (or --url) in headless Chromium with the castle of --seed, aims with the
// mouse and the keyboard, looses a stone and waits for it to come down, asks for a new castle,
// then saves pictures.
//
//   scripts/build-web.sh && node scripts/check-web.mjs OUT [--url URL] [--renderer webgl2] [--seed 3]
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
  console.error("usage: node scripts/check-web.mjs OUT [--url URL] [--renderer webgl2] [--seed 3]");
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
const seed = Number(option("--seed") ?? 3);
url += `?renderer=${option("--renderer") ?? "webgl2"}&seed=${seed}`;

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
  await press("Loose");
  await until("the loosing", (s) => s.shots === 1);
  const from = await state();
  const clock = Date.now();
  const next = await until("the next stone", (s) => s.engine === "Ready", 240);
  const speed = (next.ticks - from.ticks) / 60 / ((Date.now() - clock) / 1000);
  console.log(`played at ${speed.toFixed(2)} of real time:`, JSON.stringify(next));
  await picture("after");
  await press("NewCastle");
  const another = await until("another castle", (s) => s.seed !== seed && s.ticks > 5);
  console.log("another castle:", JSON.stringify({ ...another, buttons: undefined }));
  await picture("another");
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
