import { useMemo } from "react";
import { gameHref } from "../router";
import { useStore } from "../store";
import { libraryStats } from "../lib/stats";
import { formatNumber, formatPlaytime } from "../lib/format";
import { DemoGate } from "../components/GameBrowser";
import { PlatformBadge } from "../components/bits";
import type { Platform } from "../types";

function HBar({ label, value, max, text }: { label: React.ReactNode; value: number; max: number; text: string }) {
  return (
    <div className="hbar">
      <span className="hbar-label">{label}</span>
      <div className="hbar-track"><div className="hbar-fill" style={{ width: `${max ? (value / max) * 100 : 0}%` }} /></div>
      <span className="hbar-value">{text}</span>
    </div>
  );
}

export function Stats() {
  const { t, games, prefs } = useStore();
  const s = useMemo(() => libraryStats(games, prefs.lang), [games, prefs.lang]);
  const hours = (m: number) => formatPlaytime(m, prefs.lang);
  const maxPlat = Math.max(1, ...Object.values(s.byPlatform).map((p) => p.minutes));
  const maxMonth = Math.max(1, ...s.months.map((m) => m.minutes));
  const maxGenre = Math.max(1, ...s.genres.map((g) => g.minutes));

  return (
    <DemoGate>
      <div className="page">
        <h1>{t("stats.title")}</h1>
        <div className="cards4">
          <div className="mini"><span className="muted">{t("stats.games")}</span><strong>{formatNumber(s.owned, prefs.lang)}</strong></div>
          <div className="mini"><span className="muted">{t("stats.played")}</span><strong>{formatNumber(s.played, prefs.lang)}</strong></div>
          <div className="mini"><span className="muted">{t("stats.hours")}</span><strong>{hours(s.totalMinutes)}</strong></div>
          <div className="mini"><span className="muted">{t("stats.achievements")}</span><strong>{s.achievementsDone} / {s.achievementsTotal}</strong></div>
        </div>
        <div className="two-col">
          <section>
            <h2>{t("stats.byplatform")}</h2>
            {(["steam", "epic", "local"] as Platform[]).map((p) => (
              <HBar key={p} label={<PlatformBadge platform={p} label />} value={s.byPlatform[p].minutes} max={maxPlat} text={hours(s.byPlatform[p].minutes)} />
            ))}
            <h2>{t("stats.genres")}</h2>
            {s.genres.map((g) => <HBar key={g.name} label={g.name} value={g.minutes} max={maxGenre} text={hours(g.minutes)} />)}
          </section>
          <section>
            <h2>{t("stats.months")}</h2>
            <div className="bars tall" role="img" aria-label={t("stats.months")}>
              {s.months.map((m) => (
                <div key={m.label} className="bar-col" title={hours(m.minutes)}>
                  <div className="bar" style={{ height: `${(m.minutes / maxMonth) * 100}%` }} />
                  <span className="muted small">{m.label}</span>
                </div>
              ))}
            </div>
            <h2>{t("stats.top")}</h2>
            <ol className="plain-list numbered">
              {s.top.map((g) => (
                <li key={g.id}><a href={gameHref(g.id)}><strong>{g.title}</strong><span className="muted">{hours(g.minutes)}</span></a></li>
              ))}
            </ol>
          </section>
        </div>
      </div>
    </DemoGate>
  );
}
