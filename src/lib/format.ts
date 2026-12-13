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

/** "408,8 horas", como en la ficha y en la ventana de logros. */
export function formatHours(minutes: number, lang: Lang = "es", digits = 1): string {
  if (minutes < 60) return `${Math.round(minutes)} ${lang === "es" ? "minutos" : "minutes"}`;
  const h = (minutes / 60).toLocaleString(loc(lang), { maximumFractionDigits: digits });
  return `${h} ${lang === "es" ? "horas" : "hours"}`;
}

const dayStart = (t: number) => new Date(t).setHours(0, 0, 0, 0);
const daysAgo = (t: number, now: number) => Math.round((dayStart(now) - dayStart(t)) / 86_400_000);
const sameYear = (t: number, now: number) => new Date(t).getFullYear() === new Date(now).getFullYear();

/** "Hoy", "Ayer" o "8 de diciembre". */
export function formatDayLabel(t: number, lang: Lang = "es", now = Date.now()): string {
  const d = daysAgo(t, now);
  if (d === 0) return lang === "es" ? "Hoy" : "Today";
  if (d === 1) return lang === "es" ? "Ayer" : "Yesterday";
  return new Date(t).toLocaleDateString(loc(lang), { day: "numeric", month: "long", year: sameYear(t, now) ? undefined : "numeric" });
}

export function formatSession(iso: string, lang: Lang = "es", now = Date.now()): string {
  const t = Date.parse(iso);
  if (daysAgo(t, now) <= 1) return formatDayLabel(t, lang, now);
  return new Date(t).toLocaleDateString(loc(lang), { day: "numeric", month: "short", year: sameYear(t, now) ? undefined : "numeric" });
}

/** "30 abr 2026, 18:04". */
export function formatDateTime(iso: string, lang: Lang = "es"): string {
  return `${formatDate(iso, lang)}, ${new Date(iso).toLocaleTimeString(loc(lang), { hour: "2-digit", minute: "2-digit" })}`;
}
