// Uso: npm run release -- <patch|minor|major|X.Y.Z> [--yes]
// Sube la versión en package.json, Cargo.toml y tauri.conf.json, actualiza
// CHANGELOG.md, hace commit, crea la etiqueta vX.Y.Z y la sube a GitHub.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { createInterface } from "node:readline/promises";

const sh = (cmd, args, opts = {}) =>
  execFileSync(cmd, args, { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"], ...opts }).trim();
const git = (...args) => sh("git", args);

const args = process.argv.slice(2);
const yes = args.includes("--yes");
const bump = args.find((a) => !a.startsWith("--"));
if (!bump) {
  console.error("Uso: npm run release -- <patch|minor|major|X.Y.Z> [--yes]");
  process.exit(1);
}

if (git("status", "--porcelain")) throw new Error("Hay cambios sin confirmar. Haz commit antes.");
if (git("rev-parse", "--abbrev-ref", "HEAD") !== "main") throw new Error("Hay que estar en la rama main.");

const pkg = JSON.parse(readFileSync("package.json", "utf8"));
const [maj, min, pat] = pkg.version.split(".").map(Number);
const next = /^\d+\.\d+\.\d+$/.test(bump)
  ? bump
  : { major: `${maj + 1}.0.0`, minor: `${maj}.${min + 1}.0`, patch: `${maj}.${min}.${pat + 1}` }[bump];
if (!next) throw new Error(`Versión no válida: ${bump}`);
const tag = `v${next}`;

// Commits convencionales desde la última etiqueta.
let last = "";
try { last = git("describe", "--tags", "--abbrev=0"); } catch { /* primera release */ }
const log = git("log", ...(last ? [`${last}..HEAD`] : []), "--pretty=%s");
const groups = { feat: "Novedades", fix: "Correcciones", perf: "Rendimiento", other: "Otros cambios" };
const buckets = { feat: [], fix: [], perf: [], other: [] };
for (const line of log.split("\n").filter(Boolean)) {
  if (/^chore\(release\)/.test(line)) continue;
  const m = line.match(/^(\w+)(\([^)]*\))?!?:\s*(.+)$/);
  const type = m && buckets[m[1]] ? m[1] : "other";
  buckets[type].push(m ? m[3] : line);
}
let section = `## ${next} - ${new Date().toISOString().slice(0, 10)}\n`;
for (const [k, title] of Object.entries(groups)) {
  if (buckets[k].length) section += `\n### ${title}\n${buckets[k].map((l) => `- ${l}`).join("\n")}\n`;
}

console.log(`Versión ${pkg.version} -> ${next}\n\n${section}`);
if (!yes) {
  const rl = createInterface({ input: process.stdin, output: process.stdout });
  const answer = await rl.question(`¿Crear y subir la etiqueta ${tag}? (s/N) `);
  rl.close();
  if (!/^s/i.test(answer)) process.exit(0);
}

const edit = (file, fn) => writeFileSync(file, fn(readFileSync(file, "utf8")));
edit("package.json", (s) => s.replace(/"version": "[^"]+"/, `"version": "${next}"`));
edit("src-tauri/tauri.conf.json", (s) => s.replace(/"version": "[^"]+"/, `"version": "${next}"`));
edit("src-tauri/Cargo.toml", (s) => s.replace(/^version = "[^"]+"/m, `version = "${next}"`));
edit("CHANGELOG.md", (s) => s.replace("<!-- next -->", `<!-- next -->\n\n${section}`));
const lock = JSON.parse(readFileSync("package-lock.json", "utf8"));
lock.version = next;
lock.packages[""].version = next;
writeFileSync("package-lock.json", JSON.stringify(lock, null, 2) + "\n");
sh("cargo", ["update", "-p", "ludoteca", "--offline"], { cwd: "src-tauri" });

git("add", "-A");
git("commit", "-m", `chore(release): ${tag}`);
git("tag", "-a", tag, "-m", tag);
git("push", "origin", "main");
git("push", "origin", tag);
console.log(`\nEtiqueta ${tag} subida. El workflow «Release» está compilando.`);
