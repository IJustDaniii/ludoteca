import { useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useVirtualizer } from "@tanstack/react-virtual";
import type { Route } from "../router";
import { gameHref, navigate } from "../router";
import { useStore } from "../store";
import { api, inTauri } from "../api";
import { useRemoteImage } from "../lib/remoteImage";
import { openLink, useLocalSteam, useProfile } from "../lib/hub";
import { emptyFilters, filterGames } from "../lib/filter";
import { useUpdater } from "../useUpdater";
import { installUpdate } from "../updater";
import type { Game, Platform, Status } from "../types";
import { Menu, type MenuItem } from "./Menu";
import { G16 } from "./glyphs";

const STORE = "https://store.steampowered.com/";

/** Abrir enlaces de Steam desde el marco, avisando si falla. */
function useOpen() {
  const { toast } = useStore();
  return (url: string) => openLink(url, (e) => toast(String(e)));
}

const win = (fn: "minimize" | "toggleMaximize" | "close") => { if (inTauri()) void getCurrentWindow()[fn](); };

export function TitleBar({ route }: { route: Route }) {
  const { t, setDialog } = useStore();
  const open = useOpen();
  const profile = useProfile();
  const upd = useUpdater();
  const [max, setMax] = useState(true);
  const [inbox, setInbox] = useState(0);

  useEffect(() => {
    if (!inTauri()) return;
    const w = getCurrentWindow();
    const read = () => void w.isMaximized().then(setMax);
    read();
    let off: (() => void) | undefined;
    void w.onResized(read).then((u) => { off = u; });
    return () => off?.();
  }, []);
  useEffect(() => {
    if (inTauri()) void api.inboxList().then((l) => setInbox(l.length)).catch(() => undefined);
  }, [route.name]);

  const go = (path: string) => () => navigate(path);
  const menus: [string, MenuItem[]][] = [
    ["Steam", [
      { label: t("nav.settings"), onClick: go("/settings") },
      { label: t("side.add"), onClick: () => setDialog("add") },
      { label: t("side.scan"), onClick: () => setDialog("scan") },
      "sep",
      { label: t("menu.exit"), onClick: () => win("close") },
    ]],
    [t("menu.view"), [
      { label: t("nav.library"), onClick: go("/") },
      { label: t("nav.recent"), onClick: go("/recent") },
      { label: t("nav.favorites"), onClick: go("/favorites") },
      { label: t("nav.collections"), onClick: go("/collections") },
      { label: t("nav.achievements"), onClick: go("/achievements") },
      { label: t("nav.stats"), onClick: go("/stats") },
    ]],
    [t("menu.friends"), [{ label: t("menu.friends.list"), onClick: () => open("steam://open/friends") }]],
    [t("menu.products"), [
      { label: t("side.add"), onClick: () => setDialog("add") },
      { label: t("side.scan"), onClick: () => setDialog("scan") },
      { label: t("menu.activate"), onClick: () => open(`${STORE}account/registerkey`) },
    ]],
    [t("menu.help"), [
      { label: t("menu.support"), onClick: () => open("https://help.steampowered.com/") },
      { label: t("menu.project"), onClick: () => open("https://github.com/IJustDaniii/ludoteca") },
      { label: t("menu.updates"), onClick: go("/settings") },
    ]],
  ];

  const notices: MenuItem[] = [];
  if (upd.info?.ready) notices.push({ label: t("settings.updates.restart"), onClick: () => void installUpdate(true) });
  if (inbox) notices.push({ label: t("notify.inbox", { n: inbox }), onClick: () => setDialog("scan") });
  const pending = notices.length > 0;
  if (!pending) notices.push({ heading: t("notify.none") });

  const name = profile?.name || t("nav.profile");
  const section = route.name === "settings" || route.name === "stats" ? "profile" : "library";

  return (
    <header className="frame-top" data-tauri-drag-region>
      <nav className="menubar" aria-label={t("menu.bar")}>
        {menus.map(([label, items], i) => (
          <Menu key={label} items={items} className="menubtn">
            {i === 0 && <G16 name="logo" size={11} />}
            {label}
          </Menu>
        ))}
      </nav>
      <div className="navbar">
        <button className="arrow" aria-label={t("nav.back")} title={t("nav.back")} onClick={() => window.history.back()}><G16 name="left" size={13} /></button>
        <button className="arrow fwd" aria-label={t("nav.forward")} title={t("nav.forward")} onClick={() => window.history.forward()}><G16 name="right" size={13} /></button>
        <button className="navlink" onClick={() => open(STORE)}>{t("nav.store")}</button>
        <a className={section === "library" ? "navlink on" : "navlink"} href="#/">{t("nav.library")}</a>
        <button className="navlink" onClick={() => open("https://steamcommunity.com/")}>{t("nav.community")}</button>
        <a className={section === "profile" ? "navlink on" : "navlink"} href="#/stats">{name}</a>
      </div>
      <div className="winctl">
        <button className="chip-blue" aria-label={t("notify.news")} title={t("notify.news")} onClick={() => open(`${STORE}news/`)}><G16 name="megaphone" size={12} /></button>
        <Menu items={notices} align="right" className={pending ? "chip-green on" : "chip-green"} label={t("notify.title")}><G16 name="bell" size={11} /></Menu>
        <Menu
          align="right"
          className="account"
          items={[
            ...(profile?.url ? [{ label: t("menu.profile"), onClick: () => open(profile.url) }] : []),
            { label: t("nav.stats"), onClick: go("/stats") },
            { label: t("nav.settings"), onClick: go("/settings") },
          ]}
        >
          <span className="avatar">{profile?.avatar ? <img src={profile.avatar} alt="" /> : name.charAt(0).toUpperCase()}</span>
          <span className="who">{name}</span>
          <G16 name="chevron" size={9} className="who-chev" />
        </Menu>
        <button className="flat" aria-label={t("menu.bigpicture")} title={t("menu.bigpicture")} onClick={() => open("steam://open/bigpicture")}><G16 name="monitor" size={13} /></button>
        <button className="flat wb" aria-label={t("win.min")} onClick={() => win("minimize")}><G16 name="min" size={12} /></button>
        <button className="flat wb" aria-label={t("win.max")} onClick={() => win("toggleMaximize")}><G16 name={max ? "restore" : "max"} size={12} /></button>
        <button className="flat wb close" aria-label={t("win.close")} onClick={() => win("close")}><G16 name="close" size={12} /></button>
      </div>
    </header>
  );
}

// ---------------------------------------------------------------- barra lateral

type Item = { kind: "head"; key: string; label: string; count: number; open: boolean } | { kind: "game"; game: Game; sec: string };
type Scope = "games" | Platform;

const COLLAPSE_KEY = "ludoteca.sidebar";
const ROW = 20.33;

function loadCollapsed(): Record<string, boolean> {
  try {
    return { none: true, ...(JSON.parse(localStorage.getItem(COLLAPSE_KEY) ?? "{}") as Record<string, boolean>) };
  } catch {
    return { none: true };
  }
}

export function GameIcon({ game, className = "side-ico" }: { game: Game; className?: string }) {
  // Iconito de la tienda (se baja solo al verlo); sin él, la inicial del juego.
  const { demo } = useStore();
  const remote = useRemoteImage(game.id, "icon", !game.icon && game.remote && !demo);
  const src = game.icon ?? remote;
  return (
    <span className={className} style={{ background: src ? undefined : `hsl(${game.hue} 45% 35%)` }} aria-hidden="true">
      {src ? <img src={src} alt="" draggable={false} /> : game.title.charAt(0).toUpperCase()}
    </span>
  );
}

export function Sidebar({ route, search }: { route: Route; search: React.RefObject<HTMLInputElement | null> }) {
  const { t, games, filters, setFilters, query, setQuery } = useStore();
  const local = useLocalSteam();
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>(loadCollapsed);
  const [byRecent, setByRecent] = useState(false);
  const scroll = useRef<HTMLDivElement>(null);
  const queued = useMemo(() => new Set(local.queued), [local.queued]);

  const scope: Scope = filters.platforms.length === 1 ? filters.platforms[0] : "games";
  const toggle = (k: string) =>
    setCollapsed((c) => {
      const next = { ...c, [k]: !c[k] };
      localStorage.setItem(COLLAPSE_KEY, JSON.stringify(next));
      return next;
    });

  const items = useMemo<Item[]>(() => {
    const visible = filterGames(games, filters, query).sort((a, b) =>
      byRecent ? (b.lastPlayed ?? "").localeCompare(a.lastPlayed ?? "") : a.title.localeCompare(b.title, "es", { sensitivity: "base" }),
    );
    const out: Item[] = [];
    const section = (key: string, label: string, list: Game[]) => {
      if (!list.length) return;
      const open = !collapsed[key] || query.trim() !== "";
      out.push({ kind: "head", key, label, count: list.length, open });
      if (open) for (const game of list) out.push({ kind: "game", game, sec: key });
    };
    section("favorites", t("side.favorites"), visible.filter((g) => g.favorite));
    const collections = [...new Set(visible.flatMap((g) => g.collections))].sort((a, b) => a.localeCompare(b, "es"));
    for (const c of collections) section(`c:${c}`, c, visible.filter((g) => g.collections.includes(c)));
    section("installed", t("filter.installed.yes"), visible.filter((g) => g.installed));
    section("none", t("side.uncategorized"), visible.filter((g) => !g.installed && !g.favorite && !g.collections.length));
    return out;
  }, [games, filters, query, byRecent, collapsed, t]);

  const v = useVirtualizer({ count: items.length, getScrollElement: () => scroll.current, estimateSize: () => ROW, overscan: 12 });
  const current = route.name === "game" ? route.id : null;
  const set = (patch: Partial<typeof filters>) => setFilters({ ...filters, ...patch });

  const genres = useMemo(() => [...new Set(games.flatMap((g) => g.genres))].sort((a, b) => a.localeCompare(b, "es")), [games]);
  const STATUSES: Status[] = ["playing", "completed", "pending", "dropped"];
  const filterItems: MenuItem[] = [
    { heading: t("summary.status") },
    ...STATUSES.map((s) => ({ label: t(`status.${s}`), checked: filters.status === s, onClick: () => set({ status: filters.status === s ? "all" : s }) })),
    { heading: t("summary.genres") },
    ...genres.slice(0, 14).map((g) => ({ label: g, checked: filters.genre === g, onClick: () => set({ genre: filters.genre === g ? "" : g }) })),
    "sep",
    { label: t("filter.clear"), onClick: () => { setFilters(emptyFilters); setQuery(""); } },
  ];

  return (
    <nav className="side" aria-label={t("nav.library")}>
      <div className="side-home">
        <a className={route.name === "home" || route.name === "library" ? "home-btn on" : "home-btn"} href="#/">{t("side.home")}</a>
        <a className="grid-btn" href="#/collections" aria-label={t("nav.collections")} title={t("nav.collections")}><G16 name="grid" size={16} /></a>
      </div>
      <div className="side-tools">
        <div className="scope-row">
          <span className="scope">
            <select aria-label={t("side.scope")} value={scope} onChange={(e) => set({ platforms: e.target.value === "games" ? [] : [e.target.value as Platform] })}>
              <option value="games">{t("side.games")}</option>
              {(["steam", "epic", "local"] as Platform[]).map((p) => <option key={p} value={p}>{t(`platform.${p}`)}</option>)}
            </select>
            <G16 name="chevron" size={10} />
          </span>
          <button className={byRecent ? "tool on" : "tool"} aria-pressed={byRecent} aria-label={t("side.byrecent")} title={t("side.byrecent")} onClick={() => setByRecent((x) => !x)}><G16 name="clock" size={13} /></button>
          <button
            className={filters.installed === "yes" ? "tool on" : "tool"}
            aria-pressed={filters.installed === "yes"}
            aria-label={t("side.ready")}
            title={t("side.ready")}
            onClick={() => set({ installed: filters.installed === "yes" ? "all" : "yes" })}
          >
            <G16 name="ready" size={13} />
          </button>
        </div>
        <div className="search-row">
          <G16 name="search" size={13} />
          <input ref={search} type="search" value={query} aria-label={t("search.placeholder")} onChange={(e) => setQuery(e.target.value)} />
          <Menu items={filterItems} align="right" className="tool" label={t("side.filters")}><G16 name="filter" size={14} /></Menu>
        </div>
      </div>
      <div className="side-list" ref={scroll}>
        <div style={{ height: v.getTotalSize(), position: "relative" }}>
          {v.getVirtualItems().map((vr) => {
            const it = items[vr.index];
            const style = { position: "absolute" as const, top: 0, left: 0, width: "100%", height: vr.size, transform: `translateY(${vr.start}px)` };
            if (it.kind === "head") {
              return (
                <button key={it.key} style={style} className="side-head" aria-expanded={it.open} onClick={() => toggle(it.key)}>
                  <span className={it.open ? "pm" : "pm closed"} aria-hidden="true" />
                  <span className="lb">{it.label}</span>
                  <span className="ct">({it.count})</span>
                </button>
              );
            }
            const g = it.game;
            const isQueued = g.steamAppid !== null && queued.has(g.steamAppid);
            return (
              <a
                key={`${it.sec}-${g.id}`}
                style={style}
                className={`side-row${current === g.id ? " active" : ""}${g.installed ? "" : " dim"}${isQueued ? " queued" : ""}`}
                href={gameHref(g.id)}
                aria-current={current === g.id ? "page" : undefined}
              >
                <GameIcon game={g} />
                <span className="nm">
                  {g.title}
                  {isQueued && <span className="q"> - {t("side.queued")}</span>}
                </span>
              </a>
            );
          })}
        </div>
      </div>
    </nav>
  );
}

// ---------------------------------------------------------------- barra inferior

export function BottomBar() {
  const { t, demo, setDialog } = useStore();
  const open = useOpen();
  const local = useLocalSteam();
  const [job, setJob] = useState<{ task: string; done: number; total: number } | null>(null);
  useEffect(() => {
    if (demo || !inTauri()) return;
    let off: (() => void) | undefined;
    void api.onSyncProgress((p) => setJob(p.task === "done" || (p.done >= p.total && p.total <= 1 && p.done > 0) ? null : p)).then((u) => { off = u; });
    return () => off?.();
  }, [demo]);

  let label: string;
  if (job) {
    const name = job.task === "epic" ? t("status.job.epic") : job.task === "catalog" ? t("status.job.catalog") : job.task === "images" ? t("status.job.images") : t("status.job.steam");
    label = `${name}${job.total > 1 ? ` ${job.done}/${job.total}` : "…"}`;
  } else {
    label = local.downloaded ? t("status.downloaded", { n: local.downloaded, total: local.downloaded }) : t("status.downloads");
  }

  return (
    <footer className="bottom">
      <Menu
        up
        className="bottom-btn"
        items={[
          { label: t("side.add"), onClick: () => setDialog("add") },
          { label: t("side.scan"), onClick: () => setDialog("scan") },
          { label: t("menu.activate"), onClick: () => open(`${STORE}account/registerkey`) },
        ]}
      >
        <G16 name="plusBox" size={13} />
        {t("status.addproduct")}
      </Menu>
      <button className="bottom-btn mid" role="status" onClick={() => open("steam://open/downloads")}>
        <G16 name="download" size={13} />
        {label}
      </button>
      <button className="bottom-btn end" onClick={() => open("steam://open/friends")}>
        {t("status.chat")}
        <G16 name="people" size={13} />
      </button>
    </footer>
  );
}
