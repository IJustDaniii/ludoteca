import type { Game, Lang, Platform } from "../types";
import { achievementProgress } from "./filter";

export interface LibraryStats {
  owned: number;
  played: number;
  totalMinutes: number;
  achievementsDone: number;
  achievementsTotal: number;
  perfectGames: number;
  byPlatform: Record<Platform, { games: number; minutes: number }>;
  top: Game[];
  genres: { name: string; minutes: number }[];
  months: { label: string; minutes: number }[];
  weeks: { label: string; minutes: number }[];
  almost: Game[];
}

export function libraryStats(games: Game[], lang: Lang = "es", now = Date.now()): LibraryStats {
  const byPlatform: LibraryStats["byPlatform"] = {
    steam: { games: 0, minutes: 0 },
    epic: { games: 0, minutes: 0 },
    local: { games: 0, minutes: 0 },
  };
  const genreMap = new Map<string, number>();
  let totalMinutes = 0;
  let played = 0;
  let achievementsDone = 0;
  let achievementsTotal = 0;
  let perfectGames = 0;

  for (const g of games) {
    totalMinutes += g.minutes;
    if (g.minutes > 0) played++;
    for (const p of g.platforms) byPlatform[p].games++;
    byPlatform[g.platforms[0]].minutes += g.minutes;
    for (const genre of g.genres) genreMap.set(genre, (genreMap.get(genre) ?? 0) + g.minutes);
    const ap = achievementProgress(g);
    achievementsDone += ap.done;
    achievementsTotal += ap.total;
    if (ap.total > 0 && ap.done === ap.total) perfectGames++;
  }

  const monthFmt = new Intl.DateTimeFormat(lang === "es" ? "es-ES" : "en-US", { month: "short" });
  const nowDate = new Date(now);
  const months = Array.from({ length: 6 }, (_, i) => {
    const d = new Date(nowDate.getFullYear(), nowDate.getMonth() - (5 - i), 1);
    return { key: d.getFullYear() * 12 + d.getMonth(), label: monthFmt.format(d), minutes: 0 };
  });
  for (const g of games) {
    for (const s of g.sessions) {
      const d = new Date(s.start);
      const m = months.find((x) => x.key === d.getFullYear() * 12 + d.getMonth());
      if (m) m.minutes += s.minutes;
    }
  }

  const weekFmt = new Intl.DateTimeFormat(lang === "es" ? "es-ES" : "en-US", { day: "numeric", month: "short" });
  const dow = (nowDate.getDay() + 6) % 7;
  const thisMonday = new Date(nowDate.getFullYear(), nowDate.getMonth(), nowDate.getDate() - dow);
  const weeks = Array.from({ length: 8 }, (_, i) => {
    const d = new Date(thisMonday.getFullYear(), thisMonday.getMonth(), thisMonday.getDate() - 7 * (7 - i));
    return { start: d.getTime(), label: weekFmt.format(d), minutes: 0 };
  });
  for (const g of games) {
    for (const s of g.sessions) {
      const t = new Date(s.start).getTime();
      const w = [...weeks].reverse().find((x) => t >= x.start);
      if (w && t < w.start + 7 * 86400000) w.minutes += s.minutes;
    }
  }

  return {
    weeks: weeks.map(({ label, minutes }) => ({ label, minutes })),
    almost: games.filter((g) => { const ap = achievementProgress(g); return ap.total > 0 && ap.pct >= 75 && ap.pct < 100; }).sort((a, b) => achievementProgress(b).pct - achievementProgress(a).pct).slice(0, 8),
    owned: games.length,
    played,
    totalMinutes,
    achievementsDone,
    achievementsTotal,
    perfectGames,
    byPlatform,
    top: [...games].sort((a, b) => b.minutes - a.minutes).slice(0, 10),
    genres: [...genreMap.entries()]
      .map(([name, minutes]) => ({ name, minutes }))
      .sort((a, b) => b.minutes - a.minutes)
      .slice(0, 8),
    months: months.map(({ label, minutes }) => ({ label, minutes })),
  };
}
