import { useMemo, type ReactNode } from "react";
import type { Game, Status } from "../types";
import { useStore } from "../store";
import { emptyFilters, filterGames, hasActiveFilters, sortGames, type Sort, type SortKey } from "../lib/filter";
import { Icon } from "./Icon";
import { PlatformBadge, SkeletonGrid, StateView } from "./bits";
import { VirtualGames } from "./VirtualGames";
import type { Platform } from "../types";

const STATUSES: Status[] = ["playing", "completed", "pending", "dropped"];
const SORTS: SortKey[] = ["name", "playtime", "last", "added", "achievements"];
const PLATFORMS: Platform[] = ["steam", "epic", "local"];

export function DemoGate({ children }: { children: ReactNode }) {
  const { demoState: forced, setDemoState, t, games, loaded, setDialog } = useStore();
  const demoState = !loaded ? "loading" : games.length === 0 && forced === "normal" ? "empty" : forced;
  if (demoState === "loading") {
    return (
      <div className="demo-gate">
        <StateView kind="loading" title={t("state.loading")} />
        <SkeletonGrid />
      </div>
    );
  }
  if (demoState === "empty") {
    return (
      <StateView
        kind="empty"
        title={t("state.empty.title")}
        text={t("state.empty.text")}
        actions={
          <>
            <button className="btn primary" onClick={() => setDialog("add")}>{t("state.empty.add")}</button>
            <button className="btn" onClick={() => setDialog("scan")}>{t("side.scan")}</button>
            <a className="btn" href="#/settings">{t("state.empty.connect")}</a>
          </>
        }
      />
    );
  }
  if (demoState === "error") {
    return (
      <StateView
        kind="error"
        title={t("state.error.title")}
        text={t("state.error.text")}
        actions={<button className="btn primary" onClick={() => setDemoState("normal")}>{t("state.error.retry")}</button>}
      />
    );
  }
  return <>{children}</>;
}

export function GameBrowser({
  title,
  subtitle,
  base,
  fixedSort,
  emptyText,
  header,
}: {
  title: string;
  subtitle?: string;
  base: Game[];
  fixedSort?: Sort;
  emptyText?: string;
  header?: ReactNode;
}) {
  const { t, filters, setFilters, query, setQuery, prefs, setPrefs } = useStore();
  const sort = fixedSort ?? prefs.sort;

  const shown = useMemo(() => sortGames(filterGames(base, filters, query), sort), [base, filters, query, sort]);
  const genres = useMemo(() => [...new Set(base.flatMap((g) => g.genres))].sort((a, b) => a.localeCompare(b, "es")), [base]);
  const tags = useMemo(() => [...new Set(base.flatMap((g) => g.tags))].sort((a, b) => a.localeCompare(b, "es")), [base]);
  const active = hasActiveFilters(filters) || query.trim() !== "";
  const clear = () => {
    setFilters(emptyFilters);
    setQuery("");
  };

  return (
    <DemoGate>
      <div className="browser">
        <div className="browser-head">
          <div className="browser-title">
            <h1>{title}</h1>
            {subtitle && <span className="muted">{subtitle}</span>}
            <span className="muted count">{t("filter.count", { n: shown.length, total: base.length })}</span>
          </div>
          {header}
          <div className="toolbar">
            <div className="chips" role="group" aria-label={t("nav.platforms")}>
              {PLATFORMS.map((p) => {
                const on = filters.platforms.includes(p);
                return (
                  <button
                    key={p}
                    className={`chip${on ? " on" : ""}`}
                    aria-pressed={on}
                    onClick={() => setFilters({ ...filters, platforms: on ? filters.platforms.filter((x) => x !== p) : [...filters.platforms, p] })}
                  >
                    <PlatformBadge platform={p} label />
                  </button>
                );
              })}
            </div>
            <select aria-label={t("filter.installed.all")} value={filters.installed} onChange={(e) => setFilters({ ...filters, installed: e.target.value as typeof filters.installed })}>
              <option value="all">{t("filter.installed.all")}</option>
              <option value="yes">{t("filter.installed.yes")}</option>
              <option value="no">{t("filter.installed.no")}</option>
            </select>
            <select aria-label={t("filter.genre")} value={filters.genre} onChange={(e) => setFilters({ ...filters, genre: e.target.value })}>
              <option value="">{t("filter.genre")}</option>
              {genres.map((g) => <option key={g}>{g}</option>)}
            </select>
            <select aria-label={t("filter.tag")} value={filters.tag} onChange={(e) => setFilters({ ...filters, tag: e.target.value })}>
              <option value="">{t("filter.tag")}</option>
              {tags.map((g) => <option key={g}>{g}</option>)}
            </select>
            <select aria-label={t("status.all")} value={filters.status} onChange={(e) => setFilters({ ...filters, status: e.target.value as typeof filters.status })}>
              <option value="all">{t("status.all")}</option>
              {STATUSES.map((s) => <option key={s} value={s}>{t(`status.${s}`)}</option>)}
            </select>
            {active && <button className="btn link" onClick={clear}>{t("filter.clear")}</button>}
            <span className="spacer" />
            {!fixedSort && (
              <>
                <select aria-label={t("sort.name")} value={sort.key} onChange={(e) => setPrefs({ sort: { ...sort, key: e.target.value as SortKey } })}>
                  {SORTS.map((s) => <option key={s} value={s}>{t(`sort.${s}`)}</option>)}
                </select>
                <button
                  className="icon-btn"
                  title={sort.dir === "asc" ? t("sort.asc") : t("sort.desc")}
                  aria-label={sort.dir === "asc" ? t("sort.asc") : t("sort.desc")}
                  onClick={() => setPrefs({ sort: { ...sort, dir: sort.dir === "asc" ? "desc" : "asc" } })}
                >
                  <span className={sort.dir === "asc" ? "" : "flip"}><Icon name="chart" size={16} /></span>
                </button>
              </>
            )}
            <div className="seg" role="group">
              <button className={prefs.view === "grid" ? "on" : ""} aria-pressed={prefs.view === "grid"} title={t("view.grid")} aria-label={t("view.grid")} onClick={() => setPrefs({ view: "grid" })}><Icon name="library" size={16} /></button>
              <button className={prefs.view === "list" ? "on" : ""} aria-pressed={prefs.view === "list"} title={t("view.list")} aria-label={t("view.list")} onClick={() => setPrefs({ view: "list" })}><Icon name="list" size={16} /></button>
            </div>
            {prefs.view === "grid" && (
              <input type="range" min={130} max={280} step={10} value={prefs.size} aria-label={t("view.size")} title={t("view.size")} onChange={(e) => setPrefs({ size: Number(e.target.value) })} />
            )}
          </div>
          {prefs.view === "list" && shown.length > 0 && (
            <div className="list-head" aria-hidden="true">
              <span /><span>{t("list.name")}</span><span>{t("list.platform")}</span><span className="num">{t("list.hours")}</span><span className="num">{t("list.last")}</span><span>{t("list.achievements")}</span>
            </div>
          )}
        </div>
        <div className="browser-body">
          {shown.length === 0 ? (
            active && base.length > 0 ? (
              <StateView kind="empty" title={t("library.noresults")} text={t("library.noresults.text")} actions={<button className="btn primary" onClick={clear}>{t("filter.clear")}</button>} />
            ) : (
              <StateView kind="empty" title={emptyText ?? t("state.empty.title")} />
            )
          ) : (
            <VirtualGames games={shown} mode={prefs.view} size={prefs.size} />
          )}
        </div>
      </div>
    </DemoGate>
  );
}
