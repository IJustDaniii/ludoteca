// Capturas y medición del interfaz con Edge sin ventana (headless) sobre la versión compilada.
// Uso: node scripts/shots.mjs   (antes: npm run build && node node_modules/vite/bin/vite.js preview --port 4173)
// No abre ninguna ventana ni toca tus datos: usa los datos de ejemplo del modo demo.
import { spawn } from "node:child_process";
import { mkdtempSync, writeFileSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const EDGE = process.env.EDGE ?? "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe";
const BASE = process.env.BASE ?? "http://127.0.0.1:4173/";
const OUT = "docs/screenshots";
const PORT = 9333;
mkdirSync(OUT, { recursive: true });

const profile = mkdtempSync(join(tmpdir(), "ludoteca-shots-"));
const edge = spawn(EDGE, [`--remote-debugging-port=${PORT}`, `--user-data-dir=${profile}`, "--headless=new", "--disable-gpu", "--no-first-run", "--hide-scrollbars", "about:blank"], { stdio: "ignore" });

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function connect() {
  for (let i = 0; i < 50; i++) {
    try {
      const tabs = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
      const page = tabs.find((t) => t.type === "page");
      if (page) return new WebSocket(page.webSocketDebuggerUrl);
    } catch { /* aún arrancando */ }
    await sleep(200);
  }
  throw new Error("Edge no arrancó");
}

const ws = await connect();
await new Promise((r) => (ws.onopen = r));
let id = 0;
const pending = new Map();
ws.onmessage = (m) => {
  const d = JSON.parse(m.data);
  if (d.id && pending.has(d.id)) { pending.get(d.id)(d); pending.delete(d.id); }
};
const send = (method, params = {}) => new Promise((res) => { const n = ++id; pending.set(n, res); ws.send(JSON.stringify({ id: n, method, params })); });
const evalJs = async (expression) => (await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true })).result?.result?.value;

async function open(url, width = 1280, height = 800) {
  await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
  await send("Page.enable");
  await send("Page.navigate", { url });
  await sleep(1200);
}
async function shot(name) {
  const r = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(OUT, `${name}.png`), Buffer.from(r.result.data, "base64"));
  console.log("captura", name);
}

try {
  await open(`${BASE}?games=32#/`);
  await shot("inicio");
  await evalJs(`location.hash = "#/library"`); await sleep(800);
  await shot("biblioteca");
  const href = await evalJs(`document.querySelector('a[href^="#/game/"]')?.getAttribute("href")`);
  if (href) {
    await evalJs(`location.hash = ${JSON.stringify(href)}`); await sleep(800);
    await shot("ficha");
    await evalJs(`location.hash = ${JSON.stringify(href + "/logros")}`); await sleep(800);
    await shot("logros");
    await evalJs(`location.hash = ${JSON.stringify(href + "/sesiones")}`); await sleep(800);
    await shot("sesiones");
  }
  await evalJs(`location.hash = "#/stats"`); await sleep(800);
  await shot("estadisticas");
  await evalJs(`location.hash = "#/settings"`); await sleep(800);
  await shot("ajustes");

  // Medición: 1000 juegos en la biblioteca (interfaz, sin la parte nativa).
  await open(`about:blank`);
  const t0 = Date.now();
  await send("Page.navigate", { url: `${BASE}?games=1000#/library` });
  await sleep(300);
  let ready = false;
  for (let i = 0; i < 100 && !ready; i++) { ready = await evalJs(`document.querySelectorAll(".capsule").length > 0 || document.querySelectorAll("a[href^='#/game/']").length > 0`); if (!ready) await sleep(50); }
  const ms = Date.now() - t0;
  const m = await evalJs(`({ nodes: document.getElementsByTagName("*").length, heapMB: Math.round((performance.memory?.usedJSHeapSize ?? 0) / 1048576), links: document.querySelectorAll("a[href^='#/game/']").length })`);
  const scrollMs = await evalJs(`(async () => { const el = document.querySelector(".lib-scroll") ?? document.querySelector(".content") ?? document.scrollingElement; const t = performance.now(); for (let i = 0; i < 40; i++) { el.scrollTop += 600; await new Promise(r => requestAnimationFrame(r)); } return Math.round(performance.now() - t); })()`);
  console.log(JSON.stringify({ bibliotecaMil: { primeraPintadaMs: ms, ...m, scroll40FotogramasMs: scrollMs } }));
} finally {
  ws.close();
  edge.kill();
}
