import { useEffect, useMemo, useState } from "react";
import { api, errText, type Detail } from "../api";
import type { Game as GameT, Status } from "../types";
import { gameHref, GAME_TABS, type GameTab } from "../router";
import { useStore } from "../store";
import { useRemoteImage } from "../lib/remoteImage";
import { achievementProgress } from "../lib/filter";
import { formatPlaytime, formatRelative } from "../lib/format";
import { Icon } from "../components/Icon";
import { PlatformBadge, ProgressBar, StateView } from "../components/bits";
import { AchievementsTab } from "./AchievementsTab";
import { SessionsTab } from "./SessionsTab";
import { EditTab } from "./EditTab";

const STATUSES: Status[] = ["none", "playing", "completed", "pending", "dropped"];

export function GamePage({ id, tab }: { id: string; tab: GameTab }) {
  const { t, games, updateGame, prefs, toast, launch, running, demo, detailVersion } = useStore();
  const base = games.find((g) => g.id === id);
  const [detail, setDetail] = useState<Detail | null>(null);
  const exists = base !== undefined;

  useEffect(() => {
    if (demo || !exists) return;
    let off = false;
    api.detail(id).then((d) => { if (!off) setDetail(d); }).catch(() => undefined);
    return () => { off = true; };
  }, [id, demo, exists, detailVersion]);

  // Al abrir la ficha de un juego de Steam se pide solo lo caducado (detalles 30 días, logros 24 h).
  // Con todo al día no sale ninguna petición. Sin conexión se queda lo guardado.
  const appid = base?.steamAppid ?? null;
  const { reload } = useStore();
  useEffect(() => {
    if (demo || !appid) return;
    let off = false;
    api.steamRefresh(id).then((r) => {
      if (off || (!r.details && !r.achievements)) return;
      void reload();
      api.detail(id).then((d) => { if (!off) setDetail(d); }).catch(() => undefined);
    }).catch(() => undefined);
    return () => { off = true; };
  }, [id, appid, demo, reload]);

  const epic = base?.epicApp ?? null;
  useEffect(() => {
    if (demo || !epic) return;
    let off = false;
    api.epicRefresh(id).then((changed) => {
      if (off || !changed) return;
      void reload();
      api.detail(id).then((d) => { if (!off) setDetail(d); }).catch(() => undefined);
    }).catch(() => undefined);
    return () => { off = true; };
  }, [id, epic, demo, reload]);

  const needRemote = !!base && !base.banner && base.remote && !demo;
  const remoteBanner = useRemoteImage(id, "banner", needRemote);
  const remoteLogo = useRemoteImage(id, "logo", !!base && !base.logo && base.remote && !demo);

  const game = useMemo(() => (base && !demo && detail ? { ...base, achievements: detail.achievements, sessions: detail.sessions } : base), [base, detail, demo]);
  if (!game) {
    return (
      <StateView
        kind="empty"
        title={t("game.notfound")}
        actions={<a className="btn primary" href="#/library">{t("game.back")}</a>}
      />
    );
  }
  const bannerSrc = game.banner ?? remoteBanner;
  const logoSrc = game.logo ?? remoteLogo;
  const ap = achievementProgress(game);
  const h = game.hue;
  const isRunning = running.has(game.id);

  return (
    <div className="game">
      <div className="banner" style={{ background: bannerSrc ? undefined : `linear-gradient(120deg, hsl(${h} 60% 34%), hsl(${(h + 60) % 360} 65% 14%))`, backgroundImage: bannerSrc ? `url("${bannerSrc}")` : undefined }}>
        <a className="banner-back" href="#/library"><Icon name="back" size={16} /> {t("game.back")}</a>
        <div className="banner-logo">{logoSrc ? <img src={logoSrc} alt={game.title} /> : game.title}</div>
      </div>

      <div className="strip">
        {isRunning ? (
          <button className="btn play" disabled title={t("game.runningnote")}><Icon name="play" size={18} fill /> {t("game.running")}</button>
        ) : game.installed ? (
          <button className="btn play" onClick={() => void launch(game.id)}><Icon name="play" size={18} fill /> {t("game.play")}</button>
        ) : (
          <button className="btn play install" onClick={() => (demo || (!game.steamAppid && !game.epicApp) ? toast(t("toast.soon")) : void api.installGame(game.id).then(() => toast(t("steam.install.opened"))).catch((e) => toast(errText(e))))}><Icon name="download" size={18} /> {t("game.install")}</button>
        )}
        <div className="stat"><span className="stat-label">{t("game.playtime")}</span><span className="stat-value">{formatPlaytime(game.minutes, prefs.lang)}</span></div>
        <div className="stat"><span className="stat-label">{t("game.lastsession")}</span><span className="stat-value">{game.lastPlayed ? formatRelative(game.lastPlayed, prefs.lang) : t("never")}</span></div>
        <div className="stat stat-ach">
          <span className="stat-label">{t("game.achievements")}</span>
          {ap.total ? (
            <>
              <span className="stat-value">{ap.done}/{ap.total} <span className="muted">({ap.pct} %)</span></span>
              <ProgressBar value={ap.pct} label={t("game.achievements")} />
            </>
          ) : (
            <span className="stat-value muted">—</span>
          )}
        </div>
        <div className="stat"><span className="stat-label">{t("game.platform")}</span><span className="stat-value plats">{game.platforms.map((p) => <PlatformBadge key={p} platform={p} label />)}</span></div>
        <span className="spacer" />
        <button
          className={`icon-btn lg${game.favorite ? " fav" : ""}`}
          aria-pressed={game.favorite}
          title={t("game.favorite")}
          aria-label={t("game.favorite")}
          onClick={() => void updateGame(game.id, { favorite: !game.favorite })}
        >
          <Icon name="heart" size={20} fill={game.favorite} />
        </button>
        <select aria-label={t("summary.status")} value={game.status} onChange={(e) => void updateGame(game.id, { status: e.target.value as Status })}>
          {STATUSES.map((s) => <option key={s} value={s}>{t(`status.${s}`)}</option>)}
        </select>
      </div>

      <div className="tabs" role="tablist">
        {GAME_TABS.map((k) => (
          <a key={k} role="tab" aria-selected={tab === k} className={tab === k ? "tab on" : "tab"} href={gameHref(game.id, k)}>
            {t(`tab.${k}`)}
          </a>
        ))}
      </div>

      <div className="tab-body" role="tabpanel">
        {tab === "resumen" && <Summary game={game} />}
        {tab === "logros" && <AchievementsTab game={game} />}
        {tab === "sesiones" && <SessionsTab game={game} />}
        {tab === "editar" && <EditTab key={game.id} game={game} />}
      </div>
    </div>
  );
}

function Summary({ game }: { game: GameT }) {
  const { t } = useStore();
  const [shot, setShot] = useState(0);
  return (
    <div className="summary">
      <div className="summary-main">
        <h2>{t("summary.about")}</h2>
        <p className="desc">{game.description}</p>
        <h2>{t("summary.screenshots")}</h2>
        <div className="shots">
          {[0, 1, 2, 3].map((i) => (
            <button
              key={i}
              className={`shot${shot === i ? " on" : ""}`}
              aria-label={`${t("summary.screenshots")} ${i + 1}`}
              style={{ background: `linear-gradient(${120 + i * 40}deg, hsl(${(game.hue + i * 25) % 360} 50% 35%), hsl(${(game.hue + 70 + i * 25) % 360} 55% 15%))` }}
              onClick={() => setShot(i)}
            />
          ))}
        </div>
        <p className="muted small">{t("summary.screenshots.note")}</p>
      </div>
      <aside className="summary-side">
        <h2>{t("summary.details")}</h2>
        <dl>
          <dt>{t("summary.developer")}</dt><dd>{game.developer}</dd>
          <dt>{t("summary.publisher")}</dt><dd>{game.publisher}</dd>
          <dt>{t("summary.year")}</dt><dd>{game.year}</dd>
          <dt>{t("summary.genres")}</dt><dd className="tags">{game.genres.map((x) => <span key={x} className="tag">{x}</span>)}</dd>
          {game.tags.length > 0 && (<><dt>{t("summary.tags")}</dt><dd className="tags">{game.tags.map((x) => <span key={x} className="tag soft">{x}</span>)}</dd></>)}
          {game.collections.length > 0 && (<><dt>{t("summary.collections")}</dt><dd className="tags">{game.collections.map((x) => <a key={x} className="tag soft" href={`#/collections/${encodeURIComponent(x)}`}>{x}</a>)}</dd></>)}
          <dt>{t("summary.sources")}</dt><dd className="tags">{game.platforms.map((p) => <PlatformBadge key={p} platform={p} label />)}</dd>
          <dt>{t("summary.status")}</dt><dd>{t(`status.${game.status}`)}</dd>
        </dl>
      </aside>
    </div>
  );
}
