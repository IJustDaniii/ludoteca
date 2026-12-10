import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import type { Game } from "../types";
import { gameHref } from "../router";
import { useStore } from "../store";
import { achievementProgress } from "../lib/filter";
import { formatPlaytime, formatRelative } from "../lib/format";
import { Icon } from "./Icon";
import { Cover, PlatformBadge, ProgressBar } from "./bits";

const PAD = 24;
const GAP = 16;
const META_H = 46;
const LIST_ROW_H = 56;

export function VirtualGames({ games, mode, size }: { games: Game[]; mode: "grid" | "list"; size: number }) {
  const { t, prefs } = useStore();
  const scrollRef = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(900);
  const [active, setActive] = useState(0);
  const [, force] = useState(0);
  const pending = useRef<number | null>(null);

  useLayoutEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setWidth(el.clientWidth));
    ro.observe(el);
    setWidth(el.clientWidth);
    return () => ro.disconnect();
  }, []);

  const cols = mode === "list" ? 1 : Math.max(1, Math.floor((width - PAD * 2 + GAP) / (size + GAP)));
  const cardW = (width - PAD * 2 - GAP * (cols - 1)) / cols;
  const rowH = mode === "list" ? LIST_ROW_H : Math.round(cardW * 1.5) + META_H + GAP;
  const rows = Math.ceil(games.length / cols);

  const v = useVirtualizer({ count: rows, getScrollElement: () => scrollRef.current, estimateSize: () => rowH, overscan: 4 });
  useEffect(() => v.measure(), [v, rowH]);

  // Enfoca el elemento pendiente en cuanto está renderizado (la rejilla está virtualizada).
  useEffect(() => {
    if (pending.current === null) return;
    const el = scrollRef.current?.querySelector<HTMLElement>(`[data-idx="${pending.current}"]`);
    if (el) {
      el.focus();
      pending.current = null;
    }
  });

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const idx = Number((e.target as HTMLElement).dataset.idx);
    if (Number.isNaN(idx)) return;
    let next: number;
    switch (e.key) {
      case "ArrowRight": if (mode === "list") return; next = idx + 1; break;
      case "ArrowLeft": if (mode === "list") return; next = idx - 1; break;
      case "ArrowDown": next = idx + cols; break;
      case "ArrowUp": next = idx - cols; break;
      case "Home": next = 0; break;
      case "End": next = games.length - 1; break;
      default: return;
    }
    e.preventDefault();
    next = Math.min(games.length - 1, Math.max(0, next));
    pending.current = next;
    v.scrollToIndex(Math.floor(next / cols));
    force((n) => n + 1);
  };

  const activeIdx = Math.min(active, Math.max(0, games.length - 1));

  return (
    <div
      ref={scrollRef}
      className="vscroll"
      onKeyDown={onKeyDown}
      tabIndex={-1}
    >
      <div style={{ height: v.getTotalSize(), position: "relative" }}>
        {v.getVirtualItems().map((vr) => {
          const start = vr.index * cols;
          const slice = games.slice(start, start + cols);
          return (
            <div
              key={vr.key}
              className="vrow"
              style={{
                position: "absolute",
                top: 0,
                left: 0,
                width: "100%",
                height: vr.size,
                transform: `translateY(${vr.start}px)`,
                padding: `0 ${PAD}px`,
                display: "grid",
                gridTemplateColumns: mode === "list" ? "1fr" : `repeat(${cols}, ${cardW}px)`,
                gap: GAP,
                alignContent: "start",
              }}
            >
              {slice.map((g, i) => {
                const idx = start + i;
                const common = {
                  href: gameHref(g.id),
                  "data-idx": idx,
                  tabIndex: idx === activeIdx ? 0 : -1,
                  onFocus: () => setActive(idx),
                };
                if (mode === "list") {
                  const ap = achievementProgress(g);
                  return (
                    <a key={g.id} className="row-item" {...common}>
                      <div className="row-thumb"><Cover game={g} /></div>
                      <div className="row-name">
                        <strong>{g.title}</strong>
                        <span className="muted">{g.installed ? t("installed") : t("not.installed")}</span>
                      </div>
                      <div className="row-plat">{g.platforms.map((p) => <PlatformBadge key={p} platform={p} label />)}</div>
                      <div className="row-num">{formatPlaytime(g.minutes, prefs.lang)}</div>
                      <div className="row-num muted">{g.lastPlayed ? formatRelative(g.lastPlayed, prefs.lang) : t("never")}</div>
                      <div className="row-ach">
                        {ap.total ? (
                          <>
                            <ProgressBar value={ap.pct} label={t("list.achievements")} />
                            <span className="muted">{ap.done}/{ap.total}</span>
                          </>
                        ) : (
                          <span className="muted">—</span>
                        )}
                      </div>
                    </a>
                  );
                }
                return (
                  <a key={g.id} className="card" {...common}>
                    <div className="card-cover">
                      <Cover game={g} />
                      <div className="card-badges">{g.platforms.map((p) => <PlatformBadge key={p} platform={p} />)}</div>
                      {g.favorite && <span className="card-fav" title={t("game.favorite")}><Icon name="heart" size={14} fill /></span>}
                      {!g.installed && <span className="card-dim" aria-hidden="true" />}
                    </div>
                    <div className="card-meta">
                      <strong>{g.title}</strong>
                      <span className="muted">{formatPlaytime(g.minutes, prefs.lang)}</span>
                    </div>
                  </a>
                );
              })}
            </div>
          );
        })}
      </div>
    </div>
  );
}
