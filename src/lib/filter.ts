import type { Game, Platform, Status } from "../types";

export interface Filters {
  platforms: Platform[];
  installed: "all" | "yes" | "no";
  genre: string;
  tag: string;
  status: Status | "all";
}

export const emptyFilters: Filters = { platforms: [], installed: "all", genre: "", tag: "", status: "all" };

export type SortKey = "name" | "playtime" | "last" | "added" | "achievements";
export interface Sort {
  key: SortKey;
  dir: "asc" | "desc";
}

export const defaultSort: Sort = { key: "name", dir: "asc" };

export function normalize(s: string): string {
  return s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
}

export function achievementProgress(g: Game): { done: number; total: number; pct: number } {
  const total = g.achievements.length;
  let done = 0;
  for (const a of g.achievements) if (a.unlockedAt) done++;
  return { done, total, pct: total ? Math.round((done / total) * 100) : 0 };
}

export function hasActiveFilters(f: Filters): boolean {
  return f.platforms.length > 0 || f.installed !== "all" || f.genre !== "" || f.tag !== "" || f.status !== "all";
}

export function filterGames(games: Game[], f: Filters, query: string): Game[] {
  const q = normalize(query.trim());
  return games.filter((g) => {
    if (f.platforms.length && !g.platforms.some((p) => f.platforms.includes(p))) return false;
    if (f.installed === "yes" && !g.installed) return false;
    if (f.installed === "no" && g.installed) return false;
    if (f.genre && !g.genres.includes(f.genre)) return false;
    if (f.tag && !g.tags.includes(f.tag)) return false;
    if (f.status !== "all" && g.status !== f.status) return false;
    if (q && !normalize(g.title).includes(q)) return false;
    return true;
  });
}

export function sortGames(games: Game[], sort: Sort): Game[] {
  const sign = sort.dir === "asc" ? 1 : -1;
  const keyed = games.map((g) => {
    let value: number | string;
    switch (sort.key) {
      case "name": value = g.title; break;
      case "playtime": value = g.minutes; break;
      case "last": value = g.lastPlayed ? Date.parse(g.lastPlayed) : -1; break;
      case "added": value = Date.parse(g.addedAt); break;
      case "achievements": value = g.achievements.length ? achievementProgress(g).pct : -1; break;
    }
    return { g, value };
  });
  keyed.sort((a, b) => {
    if (typeof a.value === "string" && typeof b.value === "string") {
      return sign * a.value.localeCompare(b.value, "es", { sensitivity: "base" });
    }
    const av = a.value as number;
    const bv = b.value as number;
    // Lo que no tiene dato (-1) va siempre al final.
    if (av === -1 && bv !== -1) return 1;
    if (bv === -1 && av !== -1) return -1;
    return sign * (av - bv) || a.g.title.localeCompare(b.g.title, "es");
  });
  return keyed.map((k) => k.g);
}
