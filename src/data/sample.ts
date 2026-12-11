// Datos de ejemplo para la interfaz (hito 3). Se generan con una semilla fija por
// juego, de modo que siempre salen los mismos. No se usan en producción.
import type { Achievement, AchievementsSource, Game, Platform, Session, Status } from "../types";

const DAY = 86_400_000;

function hash(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return h >>> 0;
}

function mulberry32(seed: number): () => number {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

interface Spec {
  title: string;
  platforms: Platform[];
  genres: string[];
  developer: string;
  year: number;
  minutes?: number;
  playedDaysAgo?: number;
}

const BASE: Spec[] = [
  { title: "Red Dead Redemption 2", platforms: ["steam"], genres: ["Acción", "Aventura", "Mundo abierto"], developer: "Rockstar Games", year: 2019, minutes: 3150, playedDaysAgo: 1 },
  { title: "Balatro", platforms: ["steam"], genres: ["Cartas", "Roguelike"], developer: "LocalThunk", year: 2024 },
  { title: "Among Us", platforms: ["steam"], genres: ["Multijugador", "Deducción"], developer: "Innersloth", year: 2018 },
  { title: "Stardew Valley", platforms: ["steam"], genres: ["Simulación", "RPG"], developer: "ConcernedApe", year: 2016 },
  { title: "Subnautica", platforms: ["steam"], genres: ["Supervivencia", "Aventura"], developer: "Unknown Worlds", year: 2018 },
  { title: "Geometry Dash", platforms: ["steam"], genres: ["Plataformas", "Ritmo"], developer: "RobTop Games", year: 2014 },
  { title: "Fall Guys", platforms: ["steam", "epic"], genres: ["Multijugador", "Plataformas"], developer: "Mediatonic", year: 2020 },
  { title: "Counter-Strike 2", platforms: ["steam"], genres: ["Shooter", "Competitivo"], developer: "Valve", year: 2023 },
  { title: "Vampire Survivors", platforms: ["steam"], genres: ["Roguelike", "Acción"], developer: "poncle", year: 2022 },
  { title: "Half Sword", platforms: ["steam"], genres: ["Acción", "Físicas"], developer: "Half Sword Team", year: 2024 },
  { title: "Football Manager 26", platforms: ["steam"], genres: ["Deportes", "Estrategia"], developer: "Sports Interactive", year: 2025 },
  { title: "Marvel's Spider-Man Remastered", platforms: ["steam"], genres: ["Acción", "Aventura"], developer: "Insomniac Games", year: 2022 },
  { title: "Dead by Daylight", platforms: ["steam"], genres: ["Terror", "Multijugador"], developer: "Behaviour Interactive", year: 2016 },
  { title: "Garry's Mod", platforms: ["steam"], genres: ["Sandbox"], developer: "Facepunch Studios", year: 2006 },
  { title: "Supermarket Simulator", platforms: ["steam"], genres: ["Simulación"], developer: "Nokta Games", year: 2024 },
  { title: "Schedule I", platforms: ["steam"], genres: ["Simulación", "Mundo abierto"], developer: "TVGS", year: 2025 },
  { title: "Cube Escape: Paradox", platforms: ["steam"], genres: ["Aventura", "Puzles"], developer: "Rusty Lake", year: 2020 },
  { title: "Buckshot Roulette", platforms: ["steam"], genres: ["Terror", "Estrategia"], developer: "Mike Klubnika", year: 2024 },
  { title: "Poppy Playtime", platforms: ["steam"], genres: ["Terror", "Puzles"], developer: "Mob Entertainment", year: 2021 },
  { title: "R.E.P.O.", platforms: ["steam"], genres: ["Terror", "Cooperativo"], developer: "semiwork", year: 2025 },
  { title: "Project Zomboid", platforms: ["steam"], genres: ["Supervivencia", "Mundo abierto"], developer: "The Indie Stone", year: 2013 },
  { title: "Scritchy Scratchy", platforms: ["steam"], genres: ["Casual"], developer: "Beacon Studios", year: 2025 },
  { title: "ULTRAKILL", platforms: ["steam"], genres: ["Shooter", "Acción"], developer: "New Blood Interactive", year: 2020 },
  { title: "Control", platforms: ["epic", "steam"], genres: ["Acción", "Aventura"], developer: "Remedy Entertainment", year: 2019 },
  { title: "Alan Wake 2", platforms: ["epic"], genres: ["Terror", "Aventura"], developer: "Remedy Entertainment", year: 2023 },
  { title: "Rocket League", platforms: ["epic"], genres: ["Deportes", "Competitivo"], developer: "Psyonix", year: 2015 },
  { title: "Hades", platforms: ["epic"], genres: ["Roguelike", "Acción"], developer: "Supergiant Games", year: 2020 },
  { title: "Death Stranding Director's Cut", platforms: ["epic"], genres: ["Acción", "Aventura"], developer: "Kojima Productions", year: 2022 },
  { title: "Celeste", platforms: ["steam", "local"], genres: ["Plataformas", "Indie"], developer: "Maddy Makes Games", year: 2018 },
  { title: "Horses", platforms: ["local"], genres: ["Terror", "Indie"], developer: "Santa Ragione", year: 2023 },
  { title: "OpenTTD", platforms: ["local"], genres: ["Simulación", "Estrategia"], developer: "Equipo OpenTTD", year: 2004 },
  { title: "Hollow Knight", platforms: ["local"], genres: ["Metroidvania", "Indie"], developer: "Team Cherry", year: 2017 },
];

const TAG_POOL = ["Un jugador", "Multijugador", "Cooperativo", "Indie", "Pixel art", "Historia", "Competitivo", "Relajante", "Difícil"];
const ADJ = ["primera", "gran", "última", "secreta", "eterna", "doble", "perfecta", "legendaria", "rápida", "silenciosa"];
const NOUN = ["Victoria", "Aventura", "Caza", "Huida", "Colección", "Hazaña", "Racha", "Lección", "Sorpresa", "Travesía"];

function achievementsFor(title: string, count: number, unlockedRatio: number, rng: () => number, from: number, now: number): Achievement[] {
  const unlockedCount = Math.floor(count * unlockedRatio);
  return Array.from({ length: count }, (_, i) => {
    const unlocked = i < unlockedCount;
    return {
      id: `a${i}`,
      name: `${NOUN[i % 10]} ${ADJ[Math.floor(i / 10) % 10]}`,
      description: `Objetivo de ejemplo n.º ${i + 1} de ${title}.`,
      unlockedAt: unlocked ? new Date(from + rng() * (now - from)).toISOString() : null,
      rarity: Math.round((0.4 + rng() ** 2 * 95) * 10) / 10,
      hidden: rng() < 0.15,
    };
  });
}

function buildGame(spec: Spec, index: number, now: number): Game {
  const rng = mulberry32(hash(spec.title) + index);
  const local = spec.platforms.includes("local");
  const addedAt = now - (30 + rng() * 900) * DAY;
  const played = spec.minutes !== undefined || rng() < 0.85;

  const sessions: Session[] = [];
  if (played) {
    const n = 3 + Math.floor(rng() * 20);
    for (let i = 0; i < n; i++) {
      const minutes = 10 + Math.floor(rng() ** 1.8 * 240);
      const daysAgo = (i === 0 && spec.playedDaysAgo !== undefined ? spec.playedDaysAgo : rng() ** 1.5 * 150) + 0.01;
      sessions.push({ start: new Date(now - daysAgo * DAY - minutes * 60_000).toISOString(), minutes });
    }
    sessions.sort((a, b) => b.start.localeCompare(a.start));
  }
  const sum = sessions.reduce((s, x) => s + x.minutes, 0);
  const initial = spec.minutes !== undefined ? Math.max(0, spec.minutes - sum) : rng() < 0.3 ? Math.floor(rng() * 600) : 0;
  const minutes = played ? sum + initial : 0;
  const lastPlayed = sessions[0] ? new Date(Date.parse(sessions[0].start) + sessions[0].minutes * 60_000).toISOString() : null;

  let source: AchievementsSource = "none";
  if (spec.platforms.includes("steam")) source = "steam";
  else if (spec.platforms.includes("epic")) source = rng() < 0.7 ? "epic" : "none";
  if (spec.title === "Horses") source = "manual";

  let achievements: Achievement[] = [];
  if (source === "manual") {
    achievements = ["Sobrevivir a la primera noche", "Encontrar la llave oxidada", "Ver el final alternativo", "Terminar sin morir"].map((name, i) => ({
      id: `m${i}`,
      name,
      description: "",
      unlockedAt: i < 2 ? new Date(now - (i + 2) * DAY).toISOString() : null,
      rarity: null,
      hidden: false,
    }));
  } else if (source !== "none") {
    const count = 8 + Math.floor(rng() * 38);
    const ratio = !played ? 0 : rng() < 0.15 ? 1 : rng() ** 1.3 * 0.9;
    achievements = achievementsFor(spec.title, count, ratio, rng, addedAt, now);
  }

  const done = achievements.filter((a) => a.unlockedAt).length;
  const perfect = achievements.length > 0 && done === achievements.length;
  const recentDays = lastPlayed ? (now - Date.parse(lastPlayed)) / DAY : Infinity;
  let status: Status = "none";
  if (!played) status = "pending";
  else if (perfect || rng() < 0.08) status = "completed";
  else if (recentDays < 14) status = "playing";
  else if (recentDays > 90 && rng() < 0.4) status = "dropped";

  const tags = TAG_POOL.filter(() => rng() < 0.22).slice(0, 3);
  const collections: string[] = [];
  if (spec.genres.includes("Terror")) collections.push("Terror");
  if (spec.genres.includes("Simulación") || tags.includes("Relajante")) collections.push("Relajantes");
  if (spec.genres.includes("Multijugador") || spec.genres.includes("Cooperativo") || rng() < 0.1) collections.push("Para jugar con amigos");

  return {
    id: `${spec.platforms[0]}-${hash(spec.title + index).toString(36)}`,
    title: spec.title,
    platforms: spec.platforms,
    installed: local || (lastPlayed !== null && now - Date.parse(lastPlayed) < 30 * DAY) || rng() < 0.55,
    minutes,
    lastPlayed,
    addedAt: new Date(addedAt).toISOString(),
    hue: hash(spec.title) % 360,
    genres: spec.genres,
    tags,
    status,
    favorite: rng() < 0.18,
    developer: spec.developer,
    publisher: spec.developer,
    year: spec.year,
    description: `Texto de ejemplo para ${spec.title}. Aquí aparecerá la descripción oficial que traiga la sincronización (Steam, Epic o IGDB) o la que escribas tú. Un párrafo algo largo sirve para comprobar el ritmo de lectura, los saltos de línea y el espaciado de la ficha.`,
    notes: "",
    exePath: local ? `C:\\Users\\Usuario\\Downloads\\${spec.title.replace(/[^\w]+/g, "")}\\${spec.title.replace(/[^\w]+/g, "")}.exe` : "",
    args: "",
    workDir: "",
    achievementsSource: source,
    achDone: done,
    achTotal: achievements.length,
    achievements,
    sessions,
    collections,
    cover: null,
    banner: null,
    logo: null,
    remote: false,
    steamAppid: null,
    steamOwned: spec.platforms.includes("steam"),
    epicApp: null,
  };
}

const EXTRA_GENRES = ["Acción", "RPG", "Estrategia", "Aventura", "Simulación", "Puzles", "Shooter", "Deportes"];

/** Genera `count` juegos. Con más de los de base, añade juegos sintéticos (prueba de rendimiento). */
export function generateLibrary(count = BASE.length, now = Date.now()): Game[] {
  const specs: Spec[] = BASE.slice(0, count);
  for (let i = BASE.length; i < count; i++) {
    const rng = mulberry32(i * 7919);
    const platforms: Platform[][] = [["steam"], ["steam"], ["epic"], ["local"], ["steam", "epic"]];
    specs.push({
      title: `Juego de prueba ${String(i + 1).padStart(4, "0")}`,
      platforms: platforms[Math.floor(rng() * platforms.length)],
      genres: [EXTRA_GENRES[Math.floor(rng() * EXTRA_GENRES.length)], EXTRA_GENRES[Math.floor(rng() * EXTRA_GENRES.length)]].filter((g, k, a) => a.indexOf(g) === k),
      developer: "Estudio de prueba",
      year: 2000 + Math.floor(rng() * 26),
    });
  }
  return specs.map((s, i) => buildGame(s, i, now));
}

export const COLLECTION_NAMES = ["Terror", "Relajantes", "Para jugar con amigos"];
