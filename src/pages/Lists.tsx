import { useEffect, useMemo, useState } from "react";
import { api, type Activity } from "../api";
import { gameHref } from "../router";
import { useStore } from "../store";
import { achievementProgress } from "../lib/filter";
import { formatPercent } from "../lib/format";
import { GameBrowser } from "../components/GameBrowser";
import { Cover, Modal, ProgressBar, StateView } from "../components/bits";

export function Library() {
  const { t, games } = useStore();
  return <GameBrowser title={t("library.title")} base={games} />;
}

export function Recent() {
  const { t, games } = useStore();
  const base = useMemo(() => games.filter((g) => g.lastPlayed), [games]);
  return <GameBrowser title={t("recent.title")} base={base} fixedSort={{ key: "last", dir: "desc" }} emptyText={t("recent.empty")} />;
}

export function Favorites() {
  const { t, games } = useStore();
  const base = useMemo(() => games.filter((g) => g.favorite), [games]);
  return <GameBrowser title={t("favorites.title")} base={base} emptyText={t("favorites.empty")} />;
}

export function Collections({ id }: { id?: string }) {
  const { t, games, demo, run } = useStore();
  const [editing, setEditing] = useState<"rename" | "delete" | null>(null);
  const [draft, setDraft] = useState("");
  const collections = useMemo(
    () => [...new Set(games.flatMap((g) => g.collections))].sort((a, b) => a.localeCompare(b, "es")).map((name) => ({ name, items: games.filter((g) => g.collections.includes(name)) })).filter((c) => c.items.length > 0),
    [games],
  );
  if (id) {
    const c = collections.find((x) => x.name === id);
    return (
      <>
      <GameBrowser
        title={id}
        subtitle={t("nav.collections")}
        base={c?.items ?? []}
        emptyText={t("collections.empty")}
        header={
          <div className="form-actions">
            <a className="btn link back-link" href="#/collections">← {t("collections.back")}</a>
            {!demo && c && (
              <>
                <button className="btn" onClick={() => { setDraft(id); setEditing("rename"); }}>{t("collections.rename")}</button>
                <button className="btn danger" onClick={() => setEditing("delete")}>{t("collections.delete")}</button>
              </>
            )}
          </div>
        }
      />
      {editing === "rename" && (
        <Modal title={t("collections.rename")} onClose={() => setEditing(null)} footer={<button className="btn primary" onClick={() => { const n = draft.trim(); if (n && n !== id) void run(async () => { await api.collectionRename(id, n); location.hash = `#/collections/${encodeURIComponent(n)}`; }); setEditing(null); }}>{t("edit.save")}</button>}>
          <label>{t("collections.newname")}<input value={draft} onChange={(e) => setDraft(e.target.value)} /></label>
        </Modal>
      )}
      {editing === "delete" && (
        <Modal title={`${t("collections.delete")}: ${id}`} onClose={() => setEditing(null)} footer={<button className="btn danger" onClick={() => { void run(async () => { await api.collectionDelete(id); location.hash = "#/collections"; }); setEditing(null); }}>{t("collections.delete")}</button>}>
          <p>{t("collections.delete.hint")}</p>
        </Modal>
      )}
      </>
    );
  }
  return (
    <div className="page">
      <h1>{t("collections.title")}</h1>
      <p className="note">{t("collections.note")}</p>
      {collections.length === 0 ? (
        <StateView kind="empty" title={t("collections.empty")} />
      ) : (
        <div className="collections">
          {collections.map((c) => (
            <a key={c.name} className="collection" href={`#/collections/${encodeURIComponent(c.name)}`}>
              <div className="collage">{c.items.slice(0, 4).map((g) => <Cover key={g.id} game={g} />)}</div>
              <strong>{c.name}</strong>
              <span className="muted">{t("collections.count", { n: c.items.length })}</span>
            </a>
          ))}
        </div>
      )}
    </div>
  );
}

export function AchievementsPage() {
  const { t, games, prefs, demo } = useStore();
  const [act, setAct] = useState<Activity | null>(null);
  useEffect(() => {
    if (!demo) void api.statsActivity().then(setAct).catch(() => undefined);
  }, [demo, games]);
  const data = useMemo(() => {
    const withAch = games.filter((g) => g.achTotal > 0);
    // Con datos reales los logros más raros salen de la base de datos; en modo demo, de los juegos de ejemplo.
    const rarest = act
      ? act.rarest.map((r) => ({ g: { id: r.gameId, title: r.gameTitle }, a: { id: r.name, name: r.name, rarity: r.rarity } }))
      : withAch
          .flatMap((g) => g.achievements.filter((a) => a.unlockedAt && a.rarity !== null).map((a) => ({ g, a })))
          .sort((x, y) => (x.a.rarity ?? 0) - (y.a.rarity ?? 0))
          .slice(0, 8);
    const done = withAch.reduce((s, g) => s + achievementProgress(g).done, 0);
    const total = withAch.reduce((s, g) => s + g.achTotal, 0);
    const perfect = withAch.filter((g) => achievementProgress(g).pct === 100).length;
    const progress = [...withAch].sort((a, b) => achievementProgress(b).pct - achievementProgress(a).pct);
    return { withAch, rarest, done, total, perfect, progress };
  }, [games, act]);

  if (data.withAch.length === 0) {
    return <div className="page"><h1>{t("achievements.title")}</h1><StateView kind="empty" title={t("achievements.empty")} /></div>;
  }
  return (
    <div className="page">
      <h1>{t("achievements.title")}</h1>
      <div className="cards3">
        <div className="mini"><span className="muted">{t("achievements.unlocked")}</span><strong>{data.done} / {data.total}</strong></div>
        <div className="mini"><span className="muted">{t("achievements.games")}</span><strong>{data.withAch.length}</strong></div>
        <div className="mini"><span className="muted">{t("achievements.perfect")}</span><strong>{data.perfect}</strong></div>
      </div>
      <div className="two-col">
        <section>
          <h2>{t("achievements.rarest")}</h2>
          <ul className="plain-list">
            {data.rarest.map(({ g, a }) => (
              <li key={g.id + a.id}>
                <a href={gameHref(g.id, "logros")}>
                  <strong>{a.name}</strong>
                  <span className="muted">{g.title}</span>
                  <span className="rare">{formatPercent(a.rarity ?? 0, prefs.lang)}</span>
                </a>
              </li>
            ))}
          </ul>
        </section>
        <section>
          <h2>{t("achievements.progress")}</h2>
          <ul className="plain-list">
            {data.progress.slice(0, 14).map((g) => {
              const ap = achievementProgress(g);
              return (
                <li key={g.id}>
                  <a href={gameHref(g.id, "logros")}>
                    <strong>{g.title}</strong>
                    <ProgressBar value={ap.pct} label={g.title} />
                    <span className="muted">{ap.done}/{ap.total}</span>
                  </a>
                </li>
              );
            })}
          </ul>
        </section>
      </div>
    </div>
  );
}
