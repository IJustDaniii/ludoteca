import { describe, expect, it } from "vitest";
import { generateLibrary } from "../data/sample";
import { libraryStats } from "./stats";

const NOW = Date.parse("2026-12-10T12:00:00Z");
const games = generateLibrary(32, NOW);

describe("libraryStats", () => {
  it("cuenta juegos, jugados y horas", () => {
    const s = libraryStats(games, "es", NOW);
    expect(s.owned).toBe(games.length);
    expect(s.played).toBe(games.filter((g) => g.minutes > 0).length);
    expect(s.totalMinutes).toBe(games.reduce((n, g) => n + g.minutes, 0));
  });

  it("reparte el tiempo por plataforma sin perder minutos", () => {
    const s = libraryStats(games, "es", NOW);
    const sum = s.byPlatform.steam.minutes + s.byPlatform.epic.minutes + s.byPlatform.local.minutes;
    expect(sum).toBe(s.totalMinutes);
  });

  it("agrupa las sesiones en 8 semanas y 6 meses", () => {
    const s = libraryStats(games, "es", NOW);
    expect(s.weeks).toHaveLength(8);
    expect(s.months).toHaveLength(6);
    const inWeeks = s.weeks.reduce((n, w) => n + w.minutes, 0);
    const lastWeek = games.flatMap((g) => g.sessions).filter((x) => NOW - Date.parse(x.start) < 7 * 86400000).reduce((n, x) => n + x.minutes, 0);
    expect(inWeeks).toBeGreaterThanOrEqual(lastWeek);
  });

  it("«casi completados» solo incluye entre el 75 % y el 99 %", () => {
    const s = libraryStats(games, "es", NOW);
    for (const g of s.almost) {
      const pct = (g.achDone / g.achTotal) * 100;
      expect(pct).toBeGreaterThanOrEqual(75);
      expect(pct).toBeLessThan(100);
    }
  });
});
