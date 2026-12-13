import { useEffect, useMemo, useRef, useState } from "react";
import { api } from "../api";
import { gameHref, navigate } from "../router";
import { useStore } from "../store";
import { achievementProgress } from "../lib/filter";
import { formatDateTime, formatHours } from "../lib/format";
import { readJson } from "../lib/storage";
import { useRemoteImage } from "../lib/remoteImage";
import { G16 } from "../components/glyphs";
import { AchIcon } from "../components/AchIcon";
import { Icon } from "../components/Icon";
import type { Achievement, Game } from "../types";

type Filter = "all" | "unlocked" | "locked";
const RARE = 10;
const STATS_KEY = "ludoteca.worldstats";
const PINNING_KEY = "ludoteca.pinning";
const PINS_KEY = "ludoteca.pins";

export function AchievementsModal({ game }: { game: Game }) {
  const { t, prefs, updateGame, demo, run } = useStore();
  const [filter, setFilter] = useState<Filter>("all");
  const [query, setQuery] = useState("");
  const [stats, setStats] = useState(() => readJson(STATS_KEY, false));
  const [pinning, setPinning] = useState(() => readJson(PINNING_KEY, false));
  const [pins, setPins] = useState<string[]>(() => readJson(`${PINS_KEY}.${game.id}`, [] as string[]));
  const [draft, setDraft] = useState("");
  const panel = useRef<HTMLDivElement>(null);
  const coverRemote = useRemoteImage(game.id, "cover", !game.cover && game.remote && !demo);
  const cover = game.cover ?? coverRemote;
  const close = () => navigate(gameHref(game.id).slice(1));

  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    panel.current?.focus({ preventScroll: true });
    const key = (e: KeyboardEvent) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); navigate(gameHref(game.id).slice(1)); } };
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("keydown", key);
      prev?.focus({ preventScroll: true });
    };
  }, [game.id]);

  const ownList = game.achievementsSource === "manual" || game.achievementsSource === "none";
  // Lista de Steam de un juego que no está en la cuenta del usuario: se marca a mano.
  const manual = ownList || (game.achievementsSource === "steam" && !game.steamOwned && !demo);

  const setAch = (fn: (list: Achievement[]) => Achievement[]) =>
    void updateGame(game.id, (g) => {
      const achievements = fn(g.achievements);
      return { ...g, achievements, achTotal: achievements.length, achDone: achievements.filter((x) => x.unlockedAt).length };
    });
  const add = () => {
    const name = draft.trim();
    if (!name) return;
    if (demo) setAch((l) => [...l, { id: `m${Date.now()}`, name, description: "", unlockedAt: null, rarity: null, hidden: false }]);
    else void run(() => api.achAdd(game.id, name, ""), true);
    setDraft("");
  };
  const toggle = (a: Achievement) => {
    if (demo) setAch((l) => l.map((x) => (x.id === a.id ? { ...x, unlockedAt: x.unlockedAt ? null : new Date().toISOString() } : x)));
    else void run(() => api.achSet(game.id, a.id, !a.unlockedAt), true);
  };
  const remove = (id: string) => {
    if (demo) setAch((l) => l.filter((a) => a.id !== id));
    else void run(() => api.achDelete(game.id, id), true);
  };
  const pin = (id: string) => {
    const next = pins.includes(id) ? pins.filter((x) => x !== id) : [...pins, id];
    setPins(next);
    localStorage.setItem(`${PINS_KEY}.${game.id}`, JSON.stringify(next));
  };
  const flip = (key: string, value: boolean, set: (v: boolean) => void) => {
    set(!value);
    localStorage.setItem(key, JSON.stringify(!value));
  };

  const { pinned, unlocked, locked } = useMemo(() => {
    const q = query.trim().toLocaleLowerCase("es");
    const list = game.achievements.filter((a) => !q || `${a.name} ${a.description}`.toLocaleLowerCase("es").includes(q));
    const byDate = (a: Achievement, b: Achievement) => (b.unlockedAt ?? "").localeCompare(a.unlockedAt ?? "");
    const isPinned = (a: Achievement) => pinning && pins.includes(a.id);
    return {
      pinned: list.filter(isPinned),
      unlocked: list.filter((a) => a.unlockedAt && !isPinned(a)).sort(byDate),
      locked: list.filter((a) => !a.unlockedAt && !isPinned(a)).sort((a, b) => (b.rarity ?? 0) - (a.rarity ?? 0)),
    };
  }, [game.achievements, query, pins, pinning]);

  const ap = achievementProgress(game);
  const rare = game.achievements.filter((a) => a.unlockedAt && a.rarity !== null && a.rarity < RARE).length;
  const twoWeeks = game.sessions.filter((s) => Date.now() - Date.parse(s.start) < 14 * 86_400_000).reduce((n, s) => n + s.minutes, 0);

  const row = (a: Achievement) => {
    const secret = a.hidden && !a.unlockedAt;
    return (
      <li key={a.id} className="am-row">
        <AchIcon a={a} hue={game.hue} />
        <span className="am-text">
          <strong>{secret ? t("ach.hidden") : a.name}</strong>
          <span>{secret ? t("ach.hidden.text") : a.description}</span>
        </span>
        <span className="am-side">
          {a.unlockedAt && <span>{t("ach.unlockedon", { d: formatDateTime(a.unlockedAt, prefs.lang) })}</span>}
          {stats && a.rarity !== null && (
            <span className={a.rarity < RARE ? "am-rare" : undefined}>{t("ach.rarity", { p: `${a.rarity.toLocaleString("es-ES", { maximumFractionDigits: 1 })} %` })}</span>
          )}
        </span>
        {manual && <input type="checkbox" checked={!!a.unlockedAt} onChange={() => toggle(a)} aria-label={a.name} />}
        {ownList && <button className="am-mini" aria-label={t("sessions.delete")} title={t("sessions.delete")} onClick={() => remove(a.id)}><Icon name="trash" size={13} /></button>}
        {pinning && <button className={pins.includes(a.id) ? "am-mini on" : "am-mini"} aria-pressed={pins.includes(a.id)} aria-label={t("ach.pin")} title={t("ach.pin")} onClick={() => pin(a.id)}>★</button>}
      </li>
    );
  };
  const section = (title: string, list: Achievement[]) =>
    list.length > 0 && (
      <section>
        <h2>{title} ({list.length})</h2>
        <ul>{list.map(row)}</ul>
      </section>
    );

  return (
    <div className="am-back" onMouseDown={(e) => { if (e.target === e.currentTarget) close(); }}>
      <div className="am" ref={panel} tabIndex={-1} role="dialog" aria-modal="true" aria-label={`${t("game.achievements")} · ${game.title}`}>
        <div className="am-scroll">
          <div className="am-hero">
            {cover ? <img className="am-cover" src={cover} alt="" /> : <span className="am-cover" style={{ background: `hsl(${game.hue} 45% 30%)` }} />}
            <div className="am-info">
              <h1>{game.title}</h1>
              <p>
                <span>{t("ach.count", { done: ap.done, total: ap.total })}</span>
                <span className="am-sep" />
                <span>{t("ach.playtime", { h: formatHours(game.minutes, prefs.lang, 0), r: formatHours(twoWeeks, prefs.lang, 0) })}</span>
              </p>
              <div className="am-progress">
                <span>{t("ach.unlockedcount", { done: ap.done, total: ap.total })} <em>({ap.pct} %)</em></span>
                {rare > 0 && <span className="am-rare">{t("ach.rarecount", { n: rare })}</span>}
                <span className="am-bar" role="progressbar" aria-label={t("game.achievements")} aria-valuenow={ap.pct} aria-valuemin={0} aria-valuemax={100}><i style={{ width: `${ap.pct}%` }} /></span>
              </div>
            </div>
          </div>
          <div className="am-tools">
            <label className="am-switch">
              {t("ach.worldstats")}
              <input type="checkbox" role="switch" checked={stats} onChange={() => flip(STATS_KEY, stats, setStats)} />
            </label>
            <label className="am-switch">
              {t("ach.pinning")}
              <input type="checkbox" role="switch" checked={pinning} onChange={() => flip(PINNING_KEY, pinning, setPinning)} />
            </label>
            <span className="am-spacer" />
            <span className="am-filter">
              <select aria-label={t("ach.filter.all")} value={filter} onChange={(e) => setFilter(e.target.value as Filter)}>
                <option value="all">{t("ach.filter.all")}</option>
                <option value="unlocked">{t("ach.unlocked")}</option>
                <option value="locked">{t("ach.locked")}</option>
              </select>
              <G16 name="chevron" size={9} />
            </span>
            <span className="am-search">
              <input type="search" value={query} placeholder={t("ach.search")} aria-label={t("ach.search")} onChange={(e) => setQuery(e.target.value)} />
              <G16 name="search" size={10} />
            </span>
          </div>
          {ownList && (
            <form className="am-add" onSubmit={(e) => { e.preventDefault(); add(); }}>
              <input value={draft} placeholder={t("ach.manual.placeholder")} onChange={(e) => setDraft(e.target.value)} />
              <button type="submit">{t("ach.manual.add")}</button>
              <span>{t("ach.manual.note")}</span>
            </form>
          )}
          {section(t("ach.pinned"), pinned)}
          {filter !== "locked" && section(t("ach.unlockedtitle"), unlocked)}
          {filter !== "unlocked" && section(t("ach.locked"), locked)}
        </div>
      </div>
      <button className="am-close" aria-label={t("win.close")} onClick={close}><G16 name="close" size={16} /></button>
    </div>
  );
}
