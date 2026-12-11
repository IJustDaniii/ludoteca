import { useEffect, useState } from "react";
import { api, errText, type SteamCandidate, type SteamStatus } from "../api";
import type { Game } from "../types";
import { useStore } from "../store";
import { Modal } from "./bits";

/** Elegir a mano con qué juego de Steam se asocia uno local (portadas, metadatos y lista de logros). */
export function SteamMatchDialog({ game, onClose }: { game: Game; onClose: () => void }) {
  const { t, toast, run } = useStore();
  const [query, setQuery] = useState(game.title);
  const [list, setList] = useState<SteamCandidate[] | null>(null);
  const [status, setStatus] = useState<SteamStatus | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    void api.steamStatus().then(setStatus).catch(() => undefined);
  }, []);

  useEffect(() => {
    if (!status || status.applistSize === 0) return;
    const h = window.setTimeout(() => {
      api.steamCandidates(query).then(setList).catch((e) => toast(errText(e)));
    }, 200);
    return () => window.clearTimeout(h);
  }, [query, status, toast]);

  const pick = async (appid: number) => {
    setBusy(true);
    const ok = await run(async () => {
      await api.steamAssociate(game.id, appid);
      return true;
    }, true);
    setBusy(false);
    if (ok) {
      toast(t("steam.match.done"));
      onClose();
    }
  };

  const downloadCatalog = async () => {
    setBusy(true);
    try {
      const n = await api.steamApplistSync();
      toast(t("steam.catalog.done", { n }));
      setStatus(await api.steamStatus());
    } catch (e) {
      toast(errText(e));
    }
    setBusy(false);
  };

  return (
    <Modal title={t("steam.match.title", { name: game.title })} onClose={onClose} wide>
      {status && status.applistSize === 0 ? (
        <div className="stack">
          <p>{t("steam.match.nocatalog")}</p>
          <button className="btn primary" disabled={busy || !status.hasKey} onClick={() => void downloadCatalog()}>{busy ? t("steam.working") : t("steam.catalog.download")}</button>
          {!status.hasKey && <p className="muted small">{t("steam.needkey")}</p>}
        </div>
      ) : (
        <>
          <label>
            {t("steam.match.search")}
            <input value={query} onChange={(e) => setQuery(e.target.value)} />
          </label>
          <ul className="mcand-list">
            {(list ?? []).map((c) => (
              <li key={c.appid} className="mcand">
                <img src={c.cover} alt="" loading="lazy" onError={(e) => { (e.target as HTMLImageElement).style.visibility = "hidden"; }} />
                <div className="mcand-text">
                  <strong>{c.name}</strong>
                  <span className="muted small">AppID {c.appid} · {t("steam.match.score", { p: Math.round(c.score * 100) })}</span>
                </div>
                <button className="btn" disabled={busy} onClick={() => void pick(c.appid)}>{t("steam.match.use")}</button>
              </li>
            ))}
          </ul>
          {list !== null && list.length === 0 && <p className="muted">{t("steam.match.none")}</p>}
        </>
      )}
    </Modal>
  );
}

