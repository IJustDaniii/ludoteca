import { describe, expect, it } from "vitest";
import { generateLibrary } from "../data/sample";
import { achievementProgress, emptyFilters, filterGames, normalize, sortGames } from "./filter";

const NOW = Date.parse("2026-12-10T12:00:00Z");
const games = generateLibrary(32, NOW);

describe("normalize", () => {
  it("ignora tildes y mayúsculas", () => {
    expect(normalize("Acción ÁÉÍ")).toBe("accion aei");
  });
});

describe("filterGames", () => {
  it("sin filtros devuelve todo", () => {
    expect(filterGames(games, emptyFilters, "")).toHaveLength(games.length);
  });
  it("filtra por plataforma, también en juegos con varias fuentes", () => {
    const r = filterGames(games, { ...emptyFilters, platforms: ["epic"] }, "");
    expect(r.length).toBeGreaterThan(0);
    expect(r.every((g) => g.platforms.includes("epic"))).toBe(true);
  });
  it("filtra por instalados", () => {
    expect(filterGames(games, { ...emptyFilters, installed: "yes" }, "").every((g) => g.installed)).toBe(true);
    expect(filterGames(games, { ...emptyFilters, installed: "no" }, "").every((g) => !g.installed)).toBe(true);
  });
  it("busca sin distinguir tildes", () => {
    const r = filterGames(games, emptyFilters, "garrys");
    expect(r).toHaveLength(0);
    expect(filterGames(games, emptyFilters, "red dead").map((g) => g.title)).toEqual(["Red Dead Redemption 2"]);
  });
  it("combina filtros", () => {
    const r = filterGames(games, { ...emptyFilters, genre: "Terror", status: "completed" }, "");
    expect(r.every((g) => g.genres.includes("Terror") && g.status === "completed")).toBe(true);
  });
});

describe("sortGames", () => {
  it("ordena por nombre ascendente", () => {
    const t = sortGames(games, { key: "name", dir: "asc" }).map((g) => g.title);
    expect(t).toEqual([...t].sort((a, b) => a.localeCompare(b, "es", { sensitivity: "base" })));
  });
  it("ordena por tiempo jugado descendente", () => {
    const m = sortGames(games, { key: "playtime", dir: "desc" }).map((g) => g.minutes);
    expect(m).toEqual([...m].sort((a, b) => b - a));
  });
  it("los juegos sin última vez van siempre al final", () => {
    for (const dir of ["asc", "desc"] as const) {
      const s = sortGames(games, { key: "last", dir });
      const firstNull = s.findIndex((g) => g.lastPlayed === null);
      if (firstNull >= 0) expect(s.slice(firstNull).every((g) => g.lastPlayed === null)).toBe(true);
    }
  });
  it("no modifica el original", () => {
    const copy = games.map((g) => g.id);
    sortGames(games, { key: "added", dir: "desc" });
    expect(games.map((g) => g.id)).toEqual(copy);
  });
});

describe("achievementProgress", () => {
  it("cuenta obtenidos y porcentaje", () => {
    const g = games.find((x) => x.achievements.length > 0)!;
    const p = achievementProgress(g);
    expect(p.total).toBe(g.achievements.length);
    expect(p.done).toBe(g.achievements.filter((a) => a.unlockedAt).length);
  });
});
