import type { Lang } from "../types";

const loc = (l: Lang) => (l === "es" ? "es-ES" : "en-US");

export function formatPlaytime(minutes: number, lang: Lang = "es"): string {
  if (minutes <= 0) return lang === "es" ? "Sin jugar" : "Not played";
  if (minutes < 60) return `${Math.round(minutes)} min`;
  const h = minutes / 60;
  return `${h.toLocaleString(loc(lang), { maximumFractionDigits: h < 10 ? 1 : 0 })} h`;
}

export function formatDate(iso: string, lang: Lang = "es"): string {
  return new Date(iso).toLocaleDateString(loc(lang), { day: "numeric", month: "short", year: "numeric" });
}

export function formatRelative(iso: string, lang: Lang = "es", now = Date.now()): string {
  const diff = Math.max(0, (now - new Date(iso).getTime()) / 1000);
  const rtf = new Intl.RelativeTimeFormat(loc(lang), { numeric: "auto" });
  if (diff < 3600) return rtf.format(-Math.max(1, Math.round(diff / 60)), "minute");
  if (diff < 86400) return rtf.format(-Math.round(diff / 3600), "hour");
  if (diff < 86400 * 30) return rtf.format(-Math.round(diff / 86400), "day");
  if (diff < 86400 * 365) return rtf.format(-Math.round(diff / (86400 * 30)), "month");
  return rtf.format(-Math.round(diff / (86400 * 365)), "year");
}

export function formatPercent(n: number, lang: Lang = "es"): string {
  return `${n.toLocaleString(loc(lang), { maximumFractionDigits: 1 })} %`;
}

export function formatNumber(n: number, lang: Lang = "es"): string {
  return n.toLocaleString(loc(lang));
}
