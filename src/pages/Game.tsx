import { useEffect, useMemo, useState } from "react";
import { api, errText, type Detail, type NewsEvent } from "../api";
import type { Achievement, Game as GameT, Status } from "../types";
import { gameHref, navigate, type GameTab } from "../router";
import { useStore } from "../store";
import { useRemoteImage } from "../lib/remoteImage";
import { openLink, useDlc, useEvents, useFriends, useLocalSteam } from "../lib/hub";
import { achievementProgress } from "../lib/filter";
import { formatDayLabel, formatHours, formatSession } from "../lib/format";
import { readJson } from "../lib/storage";
import { Menu, type MenuItem } from "../components/Menu";
import { G16 } from "../components/glyphs";
import { GameIcon } from "../components/Frame";
import { AchIcon } from "../components/AchIcon";
import { Modal, PlatformBadge, StateView } from "../components/bits";
import { AchievementsModal } from "./AchievementsModal";
import { SessionsTab } from "./SessionsTab";
import { EditTab } from "./EditTab";

const STATUSES: Status[] = ["none", "playing", "completed", "pending", "dropped"];
const STORE = "https://store.steampowered.com";
const COMMUNITY = "https://steamcommunity.com";
const LATER_KEY = "ludoteca.norecommend";

type Open = (url: string) => void;

export function GamePage({ id, tab }: { id: string; tab: GameTab }) {
  const { t, games, demo, detailVersion, reload } = useStore();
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

  const game = useMemo(() => (base && !demo && detail ? { ...base, achievements: detail.achievements, sessions: detail.sessions } : base), [base, detail, demo]);
  if (!game) {
    return <StateView kind="empty" title={t("game.notfound")} actions={<a className="btn primary" href="#/">{t("game.back")}</a>} />;
  }
  return <Ficha key={game.id} game={game} tab={tab} />;
}

function Ficha({ game, tab }: { game: GameT; tab: GameTab }) {
  const { t, updateGame, prefs, toast, launch, running, demo } = useStore();
  const remoteBanner = useRemoteImage(game.id, "banner", !game.banner && game.remote && !demo);
  const remoteLogo = useRemoteImage(game.id, "logo", !game.logo && game.remote && !demo);
  const banner = game.banner ?? remoteBanner;
  const logo = game.logo ?? remoteLogo;
  const [info, setInfo] = useState(false);
  const local = useLocalSteam();
  const appid = game.steamAppid;
  const open: Open = (url) => openLink(url, (e) => toast(errText(e)));
  const ap = achievementProgress(game);
  const isRunning = running.has(game.id);
  const cloud = appid !== null && local.cloud.includes(appid);
  const queued = appid !== null && local.queued.includes(appid);

  const install = () => {
    if (demo || (!game.steamAppid && !game.epicApp)) toast(t("toast.soon"));
    else void api.installGame(game.id).then(() => toast(t("steam.install.opened"))).catch((e) => toast(errText(e)));
  };
  const goTab = (k: GameTab) => () => navigate(gameHref(game.id, k).slice(1));
  const favorite = () => void updateGame(game.id, { favorite: !game.favorite });

  const playItems: MenuItem[] = [
    { label: game.installed ? t("game.play") : t("game.install"), onClick: () => (game.installed ? void launch(game.id) : install()) },
    { label: t("game.launchoptions"), onClick: goTab("editar") },
    { label: t("tab.sesiones"), onClick: goTab("sesiones") },
  ];
  const gearItems: MenuItem[] = [
    { label: game.favorite ? t("game.unfavorite") : t("game.favorite"), onClick: favorite },
    { label: t("tab.editar"), onClick: goTab("editar") },
    { label: t("tab.sesiones"), onClick: goTab("sesiones") },
    { label: t("tab.logros"), onClick: goTab("logros") },
    { heading: t("summary.status") },
    ...STATUSES.map((s) => ({ label: t(`status.${s}`), checked: game.status === s, onClick: () => void updateGame(game.id, { status: s }) })),
  ];

  const links: [string, string][] = appid === null ? [] : [
    [t("link.store"), `${STORE}/app/${appid}`],
    [t("link.dlc"), `${STORE}/dlc/${appid}`],
    [t("link.hub"), `${COMMUNITY}/app/${appid}`],
    [t("link.points"), `${STORE}/points/shop/app/${appid}`],
    [t("link.discussions"), `${COMMUNITY}/app/${appid}/discussions/`],
    [t("link.guides"), `${COMMUNITY}/app/${appid}/guides/`],
    [t("link.workshop"), `${COMMUNITY}/app/${appid}/workshop/`],
    [t("link.market"), `${COMMUNITY}/market/search?appid=${appid}`],
    [t("link.support"), `https://help.steampowered.com/wizard/HelpWithGame/?appid=${appid}`],
  ];

  const art = banner ? `url("${banner}")` : `linear-gradient(120deg, hsl(${game.hue} 60% 34%), hsl(${(game.hue + 60) % 360} 65% 14%))`;

  return (
    <>
      <div className={tab === "logros" ? "gp blurred" : "gp"} inert={tab === "logros"}>
        <div className="gp-glow" style={{ backgroundImage: art }} />
        <div className="gp-hero">
          <div className="gp-hero-fill" style={{ backgroundImage: art }} />
          <div className={banner ? "gp-hero-art" : "gp-hero-art plain"} style={{ backgroundImage: art }} />
          <div className="gp-logo">{logo ? <img src={logo} alt={game.title} /> : <span>{game.title}</span>}</div>
          {game.installed && <span className="gp-badge">{t("filter.installed.yes")}</span>}
        </div>

        <div className="gp-bar">
          <div className="play-split">
            {isRunning ? (
              <button className="play-main" disabled title={t("game.runningnote")}><G16 name="play" size={11} />{t("game.running")}</button>
            ) : game.installed && queued ? (
              <button className="play-main install" onClick={() => open("steam://open/downloads")}>{t("game.update")}</button>
            ) : game.installed ? (
              <button className="play-main" onClick={() => void launch(game.id)}><G16 name="play" size={11} />{t("game.play")}</button>
            ) : (
              <button className="play-main install" onClick={install}>{t("game.install")}</button>
            )}
            <Menu items={playItems} className={game.installed && !queued ? "play-more" : "play-more install"} label={t("game.more")}><G16 name="caret" size={11} /></Menu>
          </div>
          <div className="gp-stats">
            {cloud && (
              <div className="gp-stat cloud">
                <G16 name="cloud" size={19} />
                <span><b>{t("game.cloud")}</b><small>{t("game.cloud.ok")}</small></span>
              </div>
            )}
            <div className="gp-stat last">
              <span><b>{t("game.lastsession")}</b><small>{game.lastPlayed ? formatSession(game.lastPlayed, prefs.lang) : t("never")}</small></span>
            </div>
            <button className="gp-stat time" onClick={goTab("sesiones")}>
              <G16 name="clockFill" size={16} />
              <span><b>{t("game.playtime")}</b><small>{formatHours(game.minutes, prefs.lang, 1)}</small></span>
            </button>
            <button className="gp-stat ach" onClick={goTab("logros")}>
              <G16 name="medal" size={20} />
              <span>
                <b>{t("game.achievements")}</b>
                <small>{ap.total ? <>{ap.done}/{ap.total}<i className="gp-achbar"><i style={{ width: `${ap.pct}%` }} /></i></> : "—"}</small>
              </span>
            </button>
          </div>
          <div className="gp-actions">
            <Menu items={gearItems} align="right" className="sq" label={t("game.settings")}><G16 name="gear" size={13} /></Menu>
            <button className="sq" aria-label={t("game.info")} title={t("game.info")} onClick={() => setInfo(true)}><G16 name="info" size={13} /></button>
            <button className={game.favorite ? "sq fav" : "sq"} aria-pressed={game.favorite} aria-label={t("game.favorite")} title={t("game.favorite")} onClick={favorite}><G16 name="heart" size={13} /></button>
          </div>
        </div>

        {links.length > 0 && (
          <nav className="gp-links" aria-label={t("link.bar")}>
            {links.map(([label, url]) => <button key={label} onClick={() => open(url)}>{label}</button>)}
          </nav>
        )}

        <div className="gp-cols">
          <div className="gp-main">
            <Recommend game={game} open={open} />
            <Activity game={game} open={open} />
          </div>
          <aside className="gp-side">
            <FriendsPanel game={game} open={open} />
            <DlcPanel game={game} open={open} />
            <AchievementsPanel game={game} />
            {appid === null && <AboutPanel game={game} />}
          </aside>
        </div>
      </div>

      {tab === "logros" && <AchievementsModal game={game} />}
      {(tab === "sesiones" || tab === "editar") && (
        <Modal wide title={`${t(`tab.${tab}`)} · ${game.title}`} onClose={goTab("resumen")}>
          {tab === "sesiones" ? <SessionsTab game={game} /> : <EditTab game={game} />}
        </Modal>
      )}
      {info && (
        <Modal wide title={game.title} onClose={() => setInfo(false)}>
          <Info game={game} />
        </Modal>
      )}
    </>
  );
}

function Recommend({ game, open }: { game: GameT; open: Open }) {
  const { t } = useStore();
  const [hidden, setHidden] = useState(() => readJson<string[]>(LATER_KEY, []).includes(game.id));
  const hours = Math.floor(game.minutes / 60);
  if (hidden || game.steamAppid === null || hours < 1) return null;
  const review = () => open(`${STORE}/app/${game.steamAppid}#app_reviews_hash`);
  return (
    <div className="gp-recommend">
      <p><em>{t("recommend.played", { n: hours })}</em><br />{t("recommend.ask")}</p>
      <button onClick={review}><G16 name="thumbUp" size={14} />{t("yes")}</button>
      <button onClick={review}><G16 name="thumbDown" size={14} />{t("no")}</button>
      <button
        className="later"
        onClick={() => {
          localStorage.setItem(LATER_KEY, JSON.stringify([...readJson<string[]>(LATER_KEY, []), game.id]));
          setHidden(true);
        }}
      >
        {t("recommend.later")}
      </button>
    </div>
  );
}

function Activity({ game, open }: { game: GameT; open: Open }) {
  const { t, prefs, updateGame, toast } = useStore();
  const events = useEvents(game.id);
  const [note, setNote] = useState(game.notes);
  const groups = useMemo(() => {
    const out: { day: string; events: NewsEvent[] }[] = [];
    for (const e of events) {
      const day = formatDayLabel(e.date * 1000, prefs.lang);
      const last = out[out.length - 1];
      if (last?.day === day) last.events.push(e);
      else out.push({ day, events: [e] });
    }
    return out;
  }, [events, prefs.lang]);

  return (
    <section className="gp-activity">
      <h2>{t("activity.title")}</h2>
      {/* Steam publica esto a tus amigos; aquí se guarda como nota propia del juego. */}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void updateGame(game.id, { notes: note.trim() });
          toast(t("activity.saved"));
        }}
      >
        <input className="gp-note" value={note} placeholder={t("activity.placeholder")} aria-label={t("activity.placeholder")} title={t("activity.note")} onChange={(e) => setNote(e.target.value)} />
      </form>
      {groups.map((g) => (
        <div key={g.day} className="gp-day">
          <h3>{g.day}</h3>
          {g.events.map((e) =>
            e.kind === "patch" ? (
              <button key={e.gid} className="news patch" onClick={() => open(e.url)}>
                <G16 name="wrench" size={36} />
                <span className="news-text"><small>{t("news.patch")}</small><strong>{e.title}</strong></span>
              </button>
            ) : (
              <article key={e.gid} className="news-wrap">
                <button className="news" onClick={() => open(e.url)}>
                  {e.image ? <img src={e.image} alt="" loading="lazy" /> : <span className="news-noimg"><GameIcon game={game} /></span>}
                  <span className="news-text">
                    <small>{t(`news.${e.kind}`)}</small>
                    <strong>{e.title}</strong>
                    <span>{e.summary}</span>
                  </span>
                </button>
                <p className="news-meta">
                  {(e.comments > 0 || e.likes > 0) && (
                    <>
                      <span>{e.comments.toLocaleString("es-ES")}<G16 name="comment" size={13} /></span>
                      <span>{e.likes.toLocaleString("es-ES")}<G16 name="thumbUp" size={13} /></span>
                    </>
                  )}
                </p>
              </article>
            ),
          )}
        </div>
      ))}
      {groups.length === 0 && <p className="gp-empty">{game.steamAppid === null ? t("activity.nolocal") : t("activity.empty")}</p>}
    </section>
  );
}

function FriendsPanel({ game, open }: { game: GameT; open: Open }) {
  const { t, prefs } = useStore();
  const friends = useFriends(game.id);
  if (!friends || friends.recent.length + friends.before.length === 0) return null;
  const time = (m: number) => t("friends.for", { t: m < 120 ? `${m} min` : `${(m / 60).toLocaleString(prefs.lang === "es" ? "es-ES" : "en-US", { maximumFractionDigits: 1 })} h` });
  return (
    <section className="gp-friends">
      <h2>{t("friends.title")}</h2>
      <div className="panel">
        {friends.recent.length > 0 && (
          <>
            <h4>{t("friends.recent", { n: friends.recent.length })}</h4>
            <ul className="friend-grid">
              {friends.recent.map((f) => (
                <li key={f.id}>
                  <button className={`friend ${f.state}`} onClick={() => open(f.url)} disabled={!f.url}>
                    <span className="ava">{f.avatar ? <img src={f.avatar} alt="" loading="lazy" /> : "?"}</span>
                    <span className="friend-text"><b>{f.name}{f.state === "away" && <sup>zᶻ</sup>}</b><small>{time(f.minutes)}</small></span>
                  </button>
                </li>
              ))}
            </ul>
          </>
        )}
        {friends.before.length > 0 && (
          <>
            <h4 className="before">{t("friends.before", { n: friends.before.length })}</h4>
            <div className="friend-row">
              {friends.before.slice(0, 17).map((f) => (
                <button key={f.id} className="ava" title={`${f.name} · ${time(f.minutes)}`} aria-label={f.name} onClick={() => open(f.url)}>
                  {f.avatar ? <img src={f.avatar} alt="" loading="lazy" /> : "?"}
                </button>
              ))}
            </div>
          </>
        )}
        <button className="panel-link" onClick={() => open(`${COMMUNITY}/my/friendsthatplay/${game.steamAppid}`)}>{t("friends.all")}</button>
      </div>
    </section>
  );
}

function DlcPanel({ game, open }: { game: GameT; open: Open }) {
  const { t } = useStore();
  const dlc = useDlc(game.id);
  if (!dlc.length) return null;
  return (
    <section className="gp-dlc">
      <h2>{t("dlc.title")}</h2>
      <div className="panel">
        {dlc.map((d) => (
          <button key={d.appid} className="dlc" onClick={() => open(d.url)}>
            {d.image ? <img src={d.image} alt="" loading="lazy" /> : <span />}
            <span><strong>{d.name}</strong><small>{d.by}</small></span>
          </button>
        ))}
      </div>
    </section>
  );
}

function AchievementsPanel({ game }: { game: GameT }) {
  const { t } = useStore();
  const ap = achievementProgress(game);
  if (!ap.total) {
    // Sin lista todavía: se puede crear una a mano.
    return (
      <section className="gp-ach">
        <h2>{t("game.achievements")}</h2>
        <div className="panel">
          <button className="panel-link" onClick={() => navigate(gameHref(game.id, "logros").slice(1))}>{t("ach.none.create")}</button>
        </div>
      </section>
    );
  }
  const done = game.achievements.filter((a) => a.unlockedAt).sort((a, b) => b.unlockedAt!.localeCompare(a.unlockedAt!));
  const pending = game.achievements.filter((a) => !a.unlockedAt);
  const latest = done[0];
  const see = () => navigate(gameHref(game.id, "logros").slice(1));
  const strip = (list: Achievement[]) =>
    list.length > 0 && (
      <div className="ach-strip">
        {list.slice(0, 9).map((a) => <span key={a.id} title={a.hidden && !a.unlockedAt ? t("ach.hidden") : a.name}><AchIcon a={a} hue={game.hue} /></span>)}
        {list.length > 9 && <em>+{list.length - 9}</em>}
      </div>
    );
  return (
    <section className="gp-ach">
      <h2>{t("game.achievements")}</h2>
      <div className="panel">
        <div className="ach-head">
          <p><b>{ap.done === ap.total ? t("ach.alldone") : t("ach.youhave")} {ap.done}/{ap.total}</b> <em>({ap.pct} %)</em></p>
          <G16 name="ribbon" size={20} />
          <span className="ach-bar"><i style={{ width: `${ap.pct}%` }} /></span>
        </div>
        {latest && (
          <button className="ach-latest" onClick={see}>
            <AchIcon a={latest} hue={game.hue} />
            <span><b>{latest.name}</b><small>{latest.description}</small></span>
          </button>
        )}
        {strip(done.slice(1))}
        {pending.length > 0 && (<><p className="ach-locked-title">{t("ach.locked")}</p>{strip(pending)}</>)}
        <button className="panel-link" onClick={see}>{t("ach.seemine")}</button>
      </div>
    </section>
  );
}

/** Para juegos sin ficha de Steam: la columna derecha enseña lo que se sabe de ellos. */
function AboutPanel({ game }: { game: GameT }) {
  const { t } = useStore();
  return (
    <section>
      <h2>{t("summary.about")}</h2>
      <div className="panel about">
        <p>{game.description || "—"}</p>
        <p>{game.platforms.map((p) => <PlatformBadge key={p} platform={p} label />)}</p>
      </div>
    </section>
  );
}

function Info({ game }: { game: GameT }) {
  const { t, demo } = useStore();
  const [shots, setShots] = useState<string[]>([]);
  useEffect(() => {
    if (!demo && game.steamAppid !== null) void api.steamScreenshots(game.id).then(setShots).catch(() => undefined);
  }, [game.id, game.steamAppid, demo]);
  return (
    <div className="info">
      <p className="desc">{game.description}</p>
      {shots.length > 0 && <div className="shots">{shots.map((s) => <img key={s} className="shot" src={s} alt="" loading="lazy" />)}</div>}
      <dl className="keys">
        <dt>{t("summary.developer")}</dt><dd>{game.developer || "—"}</dd>
        <dt>{t("summary.publisher")}</dt><dd>{game.publisher || "—"}</dd>
        <dt>{t("summary.year")}</dt><dd>{game.year || "—"}</dd>
        <dt>{t("summary.genres")}</dt><dd>{game.genres.join(", ") || "—"}</dd>
        <dt>{t("summary.tags")}</dt><dd>{game.tags.join(", ") || "—"}</dd>
        <dt>{t("summary.collections")}</dt><dd>{game.collections.join(", ") || "—"}</dd>
        <dt>{t("summary.sources")}</dt><dd className="tags">{game.platforms.map((p) => <PlatformBadge key={p} platform={p} label />)}</dd>
        <dt>{t("summary.status")}</dt><dd>{t(`status.${game.status}`)}</dd>
      </dl>
    </div>
  );
}
