import { splitScreen } from "./split-screen.js";

const params = new URLSearchParams(location.search);
const source = new URL("./index.html", location.href);
const seed = params.get("seed");
const difficulty = params.get("difficulty") ?? "";
source.searchParams.set("seed", seed && /^\d{1,10}$/.test(seed) && Number(seed) <= 0xffffffff ? seed : "3");
source.searchParams.set("difficulty", ["easy", "normal", "hard"].includes(difficulty) ? difficulty : "normal");
if (params.get("renderer") === "webgl2") { source.searchParams.set("renderer", "webgl2"); }

splitScreen({
  maxPlayers: 4,
  title: "Siege · Fastest victory",
  source,
  buttons: [
    { action: "ArrowUp", label: "↑ Previous", keys: ["KeyW", "ArrowUp"] },
    { action: "ArrowDown", label: "↓ Next", keys: ["KeyS", "ArrowDown"] },
    { action: "KeyT", label: "Engine", keys: ["KeyT", "KeyK"] },
    { action: "Space", label: "Act", keys: ["Space", "Enter"] },
    { action: "ArrowLeft", label: "− Less", keys: ["KeyA", "ArrowLeft"] },
    { action: "ArrowRight", label: "+ More", keys: ["KeyD", "ArrowRight"] },
    { action: "KeyG", label: "Next side", keys: ["KeyG", "KeyL"] },
    { action: "KeyB", label: "Withdraw", keys: ["KeyB", "KeyM"] },
    { action: "Digit1", label: "Field", keys: ["Digit1", "Digit7"] },
    { action: "Digit2", label: "Engine view", keys: ["Digit2", "Digit8"] },
    { action: "Digit3", label: "Castle", keys: ["Digit3", "Digit9"] },
    { action: "Digit4", label: "Stone", keys: ["Digit4", "Digit0"] },
  ],
  read(view) {
    const raw = Reflect.get(view, "siege");
    if (!raw) { return null; }
    const state = JSON.parse(raw);
    if (state.outcome === "lost") { return { result: "lost", status: "Defeated" }; }
    if (state.outcome === "won") {
      return { result: state.ticks, status: "Won in " + (state.ticks / 60).toFixed(1) + " s" };
    }
    return { status: "Castle " + state.seed };
  },
});
