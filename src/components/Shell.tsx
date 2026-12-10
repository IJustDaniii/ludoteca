import { useEffect, useRef } from "react";
import type { Route } from "../router";
import { navigate } from "../router";
import { useStore } from "../store";
import { emptyFilters } from "../lib/filter";
import type { Platform } from "../types";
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

export function Sidebar({ route }: { route: Route }) {
  const { t, games, filters, setFilters } = useStore();
  const active = (name: string) => (route.name === name ? "nav-item active" : "nav-item");
  const count = (p: Platform) => games.filter((g) => g.platforms.includes(p)).length;
  const goPlatform = (p: Platform) => {
    setFilters({ ...emptyFilters, platforms: [p] });
    navigate("/library");
  };
  return (
    <nav className="sidebar" aria-label="Principal">
      <div className="brand">
        <span className="brand-mark" aria-hidden="true">L</span>
        <span>{t("app.name")}</span>
      </div>
      <ul>
        {NAV.map((n) => (
          <li key={n.key}>
            <a className={active(n.key)} href={`#${n.path}`} aria-current={route.name === n.key ? "page" : undefined}>
              <Icon name={n.icon} /> {t(`nav.${n.key}`)}
            </a>
          </li>
        ))}
      </ul>
      <div className="nav-section">{t("nav.platforms")}</div>
      <ul>
        {(["steam", "epic", "local"] as Platform[]).map((p) => (
          <li key={p}>
            <button
              className={`nav-item${route.name === "library" && filters.platforms.length === 1 && filters.platforms[0] === p ? " active" : ""}`}
              onClick={() => goPlatform(p)}
            >
              <PlatformBadge platform={p} />
              {t(`platform.${p}`)}
              <span className="nav-count">{count(p)}</span>
            </button>
          </li>
        ))}
      </ul>
      <div className="spacer" />
      <a className={active("settings")} href="#/settings" aria-current={route.name === "settings" ? "page" : undefined}>
        <Icon name="gear" /> {t("nav.settings")}
      </a>
    </nav>
  );
}

export function TopBar({ route }: { route: Route }) {
  const { t, query, setQuery } = useStore();
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement;
      const typing = el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT" || el.isContentEditable;
      if ((e.key === "/" && !typing) || (e.key.toLowerCase() === "k" && (e.ctrlKey || e.metaKey))) {
        e.preventDefault();
        input.current?.focus();
        input.current?.select();
      } else if (e.key === "Escape" && !typing && route.name === "game") {
        window.history.back();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [route.name]);

  return (
    <header className="topbar">
      <button className="icon-btn" aria-label={t("nav.back")} title={t("nav.back")} onClick={() => window.history.back()}><Icon name="back" /></button>
      <button className="icon-btn" aria-label={t("nav.forward")} title={t("nav.forward")} onClick={() => window.history.forward()}><Icon name="forward" /></button>
      <label className="search">
        <Icon name="search" size={16} />
        <input
          ref={input}
          type="search"
          value={query}
          placeholder={t("search.placeholder")}
          onChange={(e) => {
            setQuery(e.target.value);
            if (e.target.value && !["library", "recent", "favorites", "collections"].includes(route.name)) navigate("/library");
          }}
        />
      </label>
      <span className="spacer" />
      <span className="demo-pill">{t("demo.pill")}</span>
    </header>
  );
}
