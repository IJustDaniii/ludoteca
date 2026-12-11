import { useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import type { Route } from "../router";
import { gameHref, navigate } from "../router";
import { useStore } from "../store";
import { api, inTauri } from "../api";
import { useRemoteImage } from "../lib/remoteImage";
import { emptyFilters, normalize } from "../lib/filter";
import type { Game, Platform } from "../types";
import { Icon, type IconName } from "./Icon";
import { PlatformBadge } from "./bits";

const NAV: { key: "home" | "library" | "recent" | "favorites" | "collections" | "achievements" | "stats"; icon: IconName; path: string }[] = [
  { key: "home", icon: "home", path: "/" },
  { key: "library", icon: "library", path: "/library" },
  { key: "recent", icon: "clock", path: "/recent" },
  { key: "favorites", icon: "heart", path: "/favorites" },
  { key: "collections", icon: "folder", path: "/collections" },
  { key: "achievements", icon: "trophy", path: "/achievements" },
  { key: "stats", icon: "chart", path: "/stats" },
];

type SectionKey = "platforms" | "favorites" | "recent" | "all";
type Item =
  | { kind: "head"; key: SectionKey; label: string; count: number }
  | { kind: "plat"; platform: Platform; count: number }
  | { kind: "game"; game: Game; sec: SectionKey };

const COLLAPSE_KEY = "ludoteca.sidebar";

function loadCollapsed(): Record<string, boolean> {
  try {
    return JSON.parse(localStorage.getItem(COLLAPSE_KEY) ?? "{}") as Record<string, boolean>;
  } catch {
    return {};
  }
}

function GameIcon({ game }: { game: Game }) {
  // Iconito de la tienda (se baja solo al verlo); sin él, la inicial del juego.
  const { demo } = useStore();
  const src = useRemoteImage(game.id, "icon", game.remote && !demo);
  return (
    <span className="side-ico" style={{ background: `hsl(${game.hue} 45% 35%)` }} aria-hidden="true">
      {src ? <img src={src} alt="" draggable={false} /> : game.title.charAt(0).toUpperCase()}
    </span>
  );
}

/** Barra lateral: buscador y secciones plegables con contador. La lista está virtualizada. */
export function Sidebar({ route, search }: { route: Route; search: React.RefObject<HTMLInputElement | null> }) {
  const { t, games, filters, setFilters, query, setQuery, setDialog } = useStore();
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>(loadCollapsed);
  const scroll = useRef<HTMLDivElement>(null);

  const toggle = (k: SectionKey) =>
    setCollapsed((c) => {
      const next = { ...c, [k]: !c[k] };
      localStorage.setItem(COLLAPSE_KEY, JSON.stringify(next));
      return next;
    });

  const items = useMemo<Item[]>(() => {
    const q = normalize(query.trim());
    const match = (g: Game) => !q || normalize(g.title).includes(q);
    const out: Item[] = [];
    const section = (key: SectionKey, label: string, list: Game[]) => {
      out.push({ kind: "head", key, label, count: list.length });
      if (!collapsed[key]) for (const game of list) out.push({ kind: "game", game, sec: key });
    };
    out.push({ kind: "head", key: "platforms", label: t("side.platforms"), count: 3 });
    if (!collapsed.platforms) for (const p of ["steam", "epic", "local"] as Platform[]) out.push({ kind: "plat", platform: p, count: games.filter((g) => g.platforms.includes(p)).length });
    const visible = games.filter(match);
    section("favorites", t("side.favorites"), visible.filter((g) => g.favorite));
    const recent = visible.filter((g) => g.lastPlayed).sort((a, b) => b.lastPlayed!.localeCompare(a.lastPlayed!)).slice(0, 15);
    section("recent", t("side.recent"), recent);
    section("all", t("side.all"), [...visible].sort((a, b) => a.title.localeCompare(b.title, "es", { sensitivity: "base" })));
    return out;
  }, [games, query, collapsed, t]);

  const v = useVirtualizer({ count: items.length, getScrollElement: () => scroll.current, estimateSize: () => 26, overscan: 12 });
  const goPlatform = (p: Platform) => {
    setFilters({ ...emptyFilters, platforms: [p] });
    navigate("/library");
  };
  const current = route.name === "game" ? route.id : null;

  return (
    <nav className="sidebar" aria-label="Principal">
      <div className="sidebar-search">
        <label className="search">
          <Icon name="search" size={15} />
          <input
            ref={search}
            type="search"
            value={query}
            placeholder={t("search.placeholder")}
            aria-label={t("search.placeholder")}
            onChange={(e) => {
              setQuery(e.target.value);
              if (e.target.value && !["library", "recent", "favorites", "collections"].includes(route.name)) navigate("/library");
            }}
          />
        </label>
      </div>
      <div className="side-list" ref={scroll}>
        <div style={{ height: v.getTotalSize(), position: "relative" }}>
          {v.getVirtualItems().map((vr) => {
            const it = items[vr.index];
            const style = { position: "absolute" as const, top: 0, left: 0, width: "100%", height: vr.size, transform: `translateY(${vr.start}px)` };
            if (it.kind === "head") {
              return (
                <button key={it.key} style={style} className="side-head" aria-expanded={!collapsed[it.key]} onClick={() => toggle(it.key)}>
                  <span className="chev" aria-hidden="true"><Icon name="forward" size={11} /></span>
                  {it.label}
                  <span className="nav-count">({it.count})</span>
                </button>
              );
            }
            if (it.kind === "plat") {
              const on = route.name === "library" && filters.platforms.length === 1 && filters.platforms[0] === it.platform;
              return (
                <button key={`p-${it.platform}`} style={style} className={`side-row${on ? " active" : ""}`} onClick={() => goPlatform(it.platform)}>
                  <PlatformBadge platform={it.platform} />
                  <span className="nm">{t(`platform.${it.platform}`)}</span>
                  <span className="nav-count">{it.count}</span>
                </button>
              );
            }
            return (
              <a
                key={`${it.sec}-${it.game.id}`}
                style={style}
                className={`side-row${current === it.game.id ? " active" : ""}${it.game.installed ? "" : " dim"}`}
                href={`#${gameHref(it.game.id).slice(1)}`}
                aria-current={current === it.game.id ? "page" : undefined}
              >
                <GameIcon game={it.game} />
                <span className="nm">{it.game.title}</span>
              </a>
            );
          })}
        </div>
      </div>
      <div className="sidebar-foot">
        <button className="btn" style={{ width: "100%", justifyContent: "flex-start" }} onClick={() => setDialog("add")}><Icon name="plus" size={14} /> {t("side.add")}</button>
        <button className="btn" style={{ width: "100%", justifyContent: "flex-start", marginTop: 4 }} onClick={() => setDialog("scan")}><Icon name="search" size={14} /> {t("side.scan")}</button>
      </div>
    </nav>
  );
}

export function TopBar({ route, search, onMenu }: { route: Route; search: React.RefObject<HTMLInputElement | null>; onMenu: () => void }) {
  const { t } = useStore();

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement;
      const typing = el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT" || el.isContentEditable;
      if ((e.key === "/" && !typing) || (e.key.toLowerCase() === "k" && (e.ctrlKey || e.metaKey))) {
        e.preventDefault();
        search.current?.focus();
        search.current?.select();
      } else if (e.key === "Escape" && !typing && route.name === "game") {
        window.history.back();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [route.name, search]);

  const tab = (key: string, icon: IconName, path: string) => (
    <a key={key} className={`toptab${route.name === key ? " active" : ""}`} href={`#${path}`} aria-current={route.name === key ? "page" : undefined}>
      <Icon name={icon} size={14} /> {t(`nav.${key as "home"}`)}
    </a>
  );

  return (
    <header className="topbar">
      <button className="icon-btn menu-toggle" aria-label={t("side.menu")} title={t("side.menu")} onClick={onMenu}><Icon name="list" size={16} /></button>
      <button className="icon-btn" aria-label={t("nav.back")} title={t("nav.back")} onClick={() => window.history.back()}><Icon name="back" size={16} /></button>
      <button className="icon-btn" aria-label={t("nav.forward")} title={t("nav.forward")} onClick={() => window.history.forward()}><Icon name="forward" size={16} /></button>
      <div className="brand">
        <span className="brand-mark" aria-hidden="true">L</span>
        <span>{t("app.name")}</span>
      </div>
      <div className="toptabs">
        {NAV.map((n) => tab(n.key, n.icon, n.path))}
        {tab("settings", "gear", "/settings")}
      </div>
      <span className="spacer" />
      <span className="demo-pill">{t("demo.pill")}</span>
    </header>
  );
}

export function StatusBar() {
  const { t, demo } = useStore();
  const [job, setJob] = useState<{ task: string; done: number; total: number } | null>(null);
  useEffect(() => {
    if (demo || !inTauri()) return;
    let off: (() => void) | undefined;
    void api.onSyncProgress((p) => setJob(p.task === "done" || (p.done >= p.total && p.total <= 1 && p.done > 0) ? null : p)).then((u) => { off = u; });
    return () => off?.();
  }, [demo]);
  const label = job ? (job.task === "epic" ? t("status.job.epic") : job.task === "catalog" ? t("status.job.catalog") : job.task === "images" ? t("status.job.images") : t("status.job.steam")) : "";
  return (
    <footer className="statusbar" role="status">
      <span className={job ? "dot busy" : "dot"} aria-hidden="true" />
      <span>{job ? `${label}${job.total > 1 ? ` ${job.done}/${job.total}` : "…"}` : t("status.idle")}</span>
      {job && job.total > 1 && <progress className="status-progress" max={job.total} value={job.done} aria-label={label} />}
      <span className="spacer" />
      <span>{t("status.downloads")}</span>
    </footer>
  );
}
