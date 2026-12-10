import { useMemo } from "react";
import type { Game } from "../types";
import { gameHref } from "../router";
import { useStore } from "../store";
import { achievementProgress } from "../lib/filter";
import { formatPlaytime } from "../lib/format";
import { DemoGate } from "../components/GameBrowser";
import { Cover, PlatformBadge } from "../components/bits";

function Row({ title, games, empty }: { title: string; games: Game[]; empty: string }) {
  const { prefs } = useStore();
  return (
    <section className="hrow" aria-label={title}>
      <h2>{title}</h2>
      {games.length === 0 ? (
        <p className="muted">{empty}</p>
      ) : (
        <div className="hrow-scroll">
          {games.map((g) => {
            const ap = achievementProgress(g);
            return (
              <a key={g.id} className="card small" href={gameHref(g.id)}>
                <div className="card-cover">
                  <Cover game={g} />
                  <div className="card-badges">{g.platforms.map((p) => <PlatformBadge key={p} platform={p} />)}</div>
                </div>
                <div className="card-meta">
                  <strong>{g.title}</strong>
                  <span className="muted">
                    {formatPlaytime(g.minutes, prefs.lang)}
                    {ap.total > 0 && ` · ${ap.pct} %`}
                  </span>
                </div>
              </a>
            );
          })}
        </div>
      )}
    </section>
  );
}

export function Home() {
  const { t, games } = useStore();
  const rows = useMemo(() => {
    const byLast = [...games].filter((g) => g.lastPlayed).sort((a, b) => b.lastPlayed!.localeCompare(a.lastPlayed!));
    return {
      cont: byLast.slice(0, 12),
      added: [...games].sort((a, b) => b.addedAt.localeCompare(a.addedAt)).slice(0, 12),
      top: [...games].sort((a, b) => b.minutes - a.minutes).slice(0, 12),
      almost: games
        .filter((g) => {
          const p = achievementProgress(g);
          return p.total > 0 && p.pct >= 60 && p.pct < 100;
        })
        .sort((a, b) => achievementProgress(b).pct - achievementProgress(a).pct)
        .slice(0, 12),
    };
  }, [games]);

  return (
    <DemoGate>
      <div className="page">
        <h1>{t("home.title")}</h1>
        <Row title={t("home.continue")} games={rows.cont} empty={t("home.row.empty")} />
        <Row title={t("home.recent")} games={rows.added} empty={t("home.row.empty")} />
        <Row title={t("home.top")} games={rows.top} empty={t("home.row.empty")} />
        <Row title={t("home.almost")} games={rows.almost} empty={t("home.row.empty")} />
      </div>
    </DemoGate>
  );
}
