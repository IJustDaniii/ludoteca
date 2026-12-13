import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useStore } from "../store";
import { gameHref } from "../router";
import { useRemoteImage } from "../lib/remoteImage";
import { useFriendCounts } from "../lib/hub";
import { emptyFilters, filterGames, sortGames, type SortKey } from "../lib/filter";
import { DemoGate } from "../components/GameBrowser";
import { StateView } from "../components/bits";
import { G16 } from "../components/glyphs";
import type { Game } from "../types";

// Medidas de la referencia (ventana de 2000 px de ancho).
const PAD_L = 19;
const PAD_R = 19;
const CARD_W = 172;
const MIN_GAP = 18;
const CARD_H = 258;
const ROW_H = 276.6;
const HEAD_H = 42;

type Sort = SortKey | "friends";
type Show = "all" | "installed" | "favorites" | `c:${string}`;
const SORT_KEY = "ludoteca.homesort";

function Capsule({ game }: { game: Game }) {
  const { demo } = useStore();
  const remote = useRemoteImage(game.id, "cover", !game.cover && game.remote && !demo);
  const src = game.cover ?? remote;
  return (
    <a className="capsule" href={gameHref(game.id)} aria-label={game.title} title={game.title}>
      {src ? <img src={src} alt="" loading="lazy" decoding="async" draggable={false} /> : <span className="capsule-fallback">{game.title}</span>}
    </a>
  );
}

export function LibraryHome() {
  const { t, games, filters, query, setFilters, setQuery } = useStore();
  const counts = useFriendCounts();
  const [sort, setSort] = useState<Sort>(() => (localStorage.getItem(SORT_KEY) as Sort | null) ?? "friends");
  const [show, setShow] = useState<Show>("all");
  const [folded, setFolded] = useState(false);
  const [top, setTop] = useState(true);
  const [width, setWidth] = useState(1651);
  const scroll = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    const el = scroll.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setWidth(el.clientWidth));
    ro.observe(el);
    setWidth(el.clientWidth);
    return () => ro.disconnect();
  });

  const collections = useMemo(() => [...new Set(games.flatMap((g) => g.collections))].sort((a, b) => a.localeCompare(b, "es")), [games]);

  const shown = useMemo(() => {
    let list = filterGames(games, filters, query);
    if (show === "installed") list = list.filter((g) => g.installed);
    else if (show === "favorites") list = list.filter((g) => g.favorite);
    else if (show.startsWith("c:")) list = list.filter((g) => g.collections.includes(show.slice(2)));
    if (sort === "friends") {
      const n = (g: Game) => (g.steamAppid === null ? 0 : counts[String(g.steamAppid)] ?? 0);
      return sortGames(list, { key: "name", dir: "asc" }).sort((a, b) => n(b) - n(a));
    }
    return sortGames(list, { key: sort, dir: sort === "name" ? "asc" : "desc" });
  }, [games, filters, query, show, sort, counts]);

  const inner = width - PAD_L - PAD_R;
  const cols = Math.max(1, Math.floor((inner + MIN_GAP) / (CARD_W + MIN_GAP)));
  const gap = cols > 1 ? (inner - cols * CARD_W) / (cols - 1) : 0;
  const rows = folded ? 0 : Math.ceil(shown.length / cols);
  const v = useVirtualizer({ count: rows, getScrollElement: () => scroll.current, estimateSize: () => ROW_H, overscan: 2, scrollMargin: HEAD_H });
  useEffect(() => { scroll.current?.scrollTo({ top: 0 }); }, [sort, show, query]);

  return (
    <DemoGate>
      <div className="lib">
        <div className="lib-scroll" ref={scroll} onScroll={(e) => setTop((e.target as HTMLElement).scrollTop < 40)}>
          <div className="lib-head">
            <span className="lib-show">
              <select aria-label={t("lib.show")} value={show} onChange={(e) => setShow(e.target.value as Show)}>
                <option value="all">{t("lib.all")}</option>
                <option value="installed">{t("filter.installed.yes")}</option>
                <option value="favorites">{t("side.favorites")}</option>
                {collections.map((c) => <option key={c} value={`c:${c}`}>{c}</option>)}
              </select>
              <span aria-hidden="true" className="lib-show-text">
                {show === "all" ? t("lib.all") : show === "installed" ? t("filter.installed.yes") : show === "favorites" ? t("side.favorites") : show.slice(2)}
                <em>({shown.length})</em>
                <G16 name="chevron" size={11} />
              </span>
            </span>
            <span className="lib-sortlabel">{t("lib.sortby")}</span>
            <span className="lib-sort">
              <select
                aria-label={t("lib.sortby")}
                value={sort}
                onChange={(e) => {
                  setSort(e.target.value as Sort);
                  localStorage.setItem(SORT_KEY, e.target.value);
                }}
              >
                <option value="friends">{t("lib.sort.friends")}</option>
                {(["name", "playtime", "last", "added", "achievements"] as SortKey[]).map((s) => <option key={s} value={s}>{t(`sort.${s}`)}</option>)}
              </select>
              <G16 name="chevron" size={9} />
            </span>
            <span className="rule" />
            <button className={folded ? "fold folded" : "fold"} aria-expanded={!folded} aria-label={t("lib.fold")} title={t("lib.fold")} onClick={() => setFolded((f) => !f)}>
              <G16 name="chevronUp" size={10} />
            </button>
          </div>
          {shown.length === 0 ? (
            <StateView
              kind="empty"
              title={t("library.noresults")}
              text={t("library.noresults.text")}
              actions={<button className="btn primary" onClick={() => { setFilters(emptyFilters); setQuery(""); setShow("all"); }}>{t("filter.clear")}</button>}
            />
          ) : (
            <div style={{ height: v.getTotalSize(), position: "relative" }}>
              {v.getVirtualItems().map((vr) => (
                <div
                  key={vr.key}
                  className="lib-row"
                  style={{ transform: `translateY(${vr.start - HEAD_H}px)`, height: CARD_H, padding: `0 ${PAD_R}px 0 ${PAD_L}px`, gap, gridTemplateColumns: `repeat(${cols}, ${CARD_W}px)` }}
                >
                  {shown.slice(vr.index * cols, (vr.index + 1) * cols).map((g) => <Capsule key={g.id} game={g} />)}
                </div>
              ))}
            </div>
          )}
        </div>
        {!top && <button className="to-top" onClick={() => scroll.current?.scrollTo({ top: 0, behavior: "smooth" })}>{t("lib.totop")}</button>}
      </div>
    </DemoGate>
  );
}
