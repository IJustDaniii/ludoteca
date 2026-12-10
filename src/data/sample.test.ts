import { describe, expect, it } from "vitest";
import { generateLibrary } from "./sample";
import { libraryStats } from "../lib/stats";

const NOW = Date.parse("2026-12-10T12:00:00Z");

describe("generateLibrary", () => {
  it("es determinista", () => {
    expect(generateLibrary(32, NOW)).toEqual(generateLibrary(32, NOW));
  });
  it("genera 1.000 juegos con ids únicos", () => {
    const g = generateLibrary(1000, NOW);
    expect(g).toHaveLength(1000);
    expect(new Set(g.map((x) => x.id)).size).toBe(1000);
  });
  it("el tiempo total no es menor que la suma de sesiones", () => {
    for (const g of generateLibrary(200, NOW)) {
      expect(g.minutes).toBeGreaterThanOrEqual(g.sessions.reduce((s, x) => s + x.minutes, 0));
    }
  });
  it("los juegos sin jugar no tienen sesiones ni logros", () => {
    for (const g of generateLibrary(200, NOW).filter((x) => x.minutes === 0)) {
      expect(g.sessions).toHaveLength(0);
      expect(g.lastPlayed).toBeNull();
      expect(g.achievements.every((a) => a.unlockedAt === null)).toBe(true);
    }
  });
  it("incluye juegos con varias fuentes y logros manuales", () => {
    const g = generateLibrary(32, NOW);
    expect(g.some((x) => x.platforms.length > 1)).toBe(true);
    expect(g.find((x) => x.title === "Horses")?.achievementsSource).toBe("manual");
  });
});

describe("libraryStats", () => {
  it("suma horas y logros", () => {
    const games = generateLibrary(32, NOW);
    const s = libraryStats(games, "es", NOW);
    expect(s.owned).toBe(32);
    expect(s.totalMinutes).toBe(games.reduce((a, g) => a + g.minutes, 0));
    expect(s.months).toHaveLength(6);
    expect(s.top[0].minutes).toBeGreaterThanOrEqual(s.top[1].minutes);
  });
});
