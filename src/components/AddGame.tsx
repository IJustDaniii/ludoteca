import { useCallback, useEffect, useRef, useState } from "react";
import { api, errText, type CatalogHit, type CatalogInfo } from "../api";
import { useStore } from "../store";
import { navigate } from "../router";
import { forgetAll } from "../lib/remoteImage";
import type { Game } from "../types";
import { Modal } from "./bits";

const hide = (e: { currentTarget: HTMLImageElement }) => {
  e.currentTarget.style.visibility = "hidden";
};

/**
 * Asistente para meter un juego (o identificar uno que ya está): se busca, se ve su ficha antes de
 * guardarla y al confirmar se descarga todo lo suyo.
 */
export function AddGameDialog({ game, onClose }: { game?: Game; onClose?: () => void }) {
  const { t, setDialog, run, toast, demo } = useStore();
  const [exe, setExe] = useState("");
  const [query, setQuery] = useState(game?.title ?? "");
  const [hits, setHits] = useState<CatalogHit[] | null>(null);
  const [searching, setSearching] = useState(false);
  const [picked, setPicked] = useState<string | null>(null);
  const [info, setInfo] = useState<CatalogInfo | null>(null);
  const [loading, setLoading] = useState(false);
  const [step, setStep] = useState<string | null>(null);
  const searchSeq = useRef(0);
  const infoSeq = useRef(0);
  const close = useCallback(() => (onClose ? onClose() : setDialog(null)), [onClose, setDialog]);
  const busy = step !== null;
  const guard = useCallback(() => {
    if (!busy) close();
  }, [busy, close]);

  useEffect(() => {
    const seq = ++searchSeq.current;
    const term = query.trim();
    if (demo || term.length < 2) {
      setHits(null);
      setSearching(false);
      return;
    }
    setSearching(true);
    const timer = window.setTimeout(() => {
      api
        .catalogSearch(term)
        .then((list) => {
          if (seq === searchSeq.current) setHits(list);
        })
        .catch((e) => {
          if (seq === searchSeq.current) {
            setHits([]);
            toast(errText(e));
          }
        })
        .finally(() => {
          if (seq === searchSeq.current) setSearching(false);
        });
    }, 350);
    return () => window.clearTimeout(timer);
  }, [query, demo, toast]);

  const choose = (hit: CatalogHit) => {
    const seq = ++infoSeq.current;
    setPicked(`${hit.source}:${hit.id}:${hit.name}`);
    setInfo(null);
    setLoading(true);
    api
      .catalogInfo(hit)
      .then((i) => {
        if (seq === infoSeq.current) setInfo(i);
      })
      .catch((e) => {
        if (seq === infoSeq.current) toast(errText(e));
      })
      .finally(() => {
        if (seq === infoSeq.current) setLoading(false);
      });
  };

  const manual = () => {
    ++infoSeq.current;
    setPicked("manual");
    setLoading(false);
    setInfo({ title: query.trim(), description: "", developer: "", publisher: "", year: 0, genres: [], cover: null, banner: null, logo: null, icon: null, steamAppid: null, achievements: 0, existing: null });
  };

  const pickExe = async () => {
    if (demo) return toast(t("demo.action"));
    try {
      const p = await api.pickExe();
      if (!p) return;
      setExe(p);
      if (!query.trim()) setQuery(await api.suggestTitle(p));
    } catch (e) {
      toast(errText(e));
    }
  };

  const target = game?.id ?? info?.existing ?? null;
  // Un juego que ya está y no trae ejecutable no tiene nada que guardar: se abre su ficha.
  const onlyOpen = !game && !!info?.existing && !exe;

  const confirm = async () => {
    if (!info) return;
    if (onlyOpen) {
      close();
      navigate(`/game/${encodeURIComponent(info.existing!)}`);
      return;
    }
    setStep("save");
    const stop = await api.onCatalogProgress(setStep);
    const id = await run(() => api.catalogAdd(info, exe || null, target), true);
    stop();
    setStep(null);
    if (!id) return;
    forgetAll();
    toast(t("add.done", { name: info.title }));
    close();
    navigate(`/game/${encodeURIComponent(id)}`);
  };

  const meta = info ? [info.year || "", info.developer, info.genres.slice(0, 3).join(", ")].filter(Boolean).join(" · ") : "";

  return (
    <Modal
      wide
      title={game ? t("add.identify.title", { name: game.title }) : t("add.title")}
      onClose={guard}
      footer={
        <>
          {!game && (
            <div className="addg-exe">
              <button className="btn" onClick={() => void pickExe()} disabled={busy}>{exe ? t("add.change") : t("add.pick")}</button>
              <span title={exe}>{exe || t("add.exe.none")}</span>
            </div>
          )}
          <button className="btn addg-go" disabled={!info || busy} onClick={() => void confirm()}>
            {game ? t("add.identify.confirm") : onlyOpen ? t("add.open") : info?.existing ? t("add.confirm.exe") : t("add.confirm")}
          </button>
        </>
      }
    >
      <div className="addg">
        <div className="addg-side">
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t("add.search.ph")} aria-label={t("add.search")} disabled={busy} />
          <div className="addg-hits">
            {searching && <p className="muted">{t("add.searching")}</p>}
            {!searching && hits?.length === 0 && <p className="muted">{t("add.none")}</p>}
            {(hits ?? []).map((h) => {
              const key = `${h.source}:${h.id}:${h.name}`;
              return (
                <button key={key} className={`addg-hit${picked === key ? " on" : ""}`} aria-pressed={picked === key} disabled={busy} onClick={() => choose(h)}>
                  <span className="addg-thumb">
                    {h.name.slice(0, 1)}
                    {h.thumb && <img src={h.thumb} alt="" onError={hide} />}
                  </span>
                  <span className="addg-name">
                    <b>{h.name}</b>
                    <small>{h.source === "steam" ? t("add.steam") : t("add.other")}{h.year ? ` · ${h.year}` : ""}</small>
                  </span>
                </button>
              );
            })}
            {!game && query.trim().length >= 2 && !searching && (
              <button className="addg-manual" disabled={busy} onClick={manual}>{t("add.manual", { name: query.trim() })}</button>
            )}
          </div>
        </div>
        <div className="addg-preview" aria-live="polite">
          {!info ? (
            <p className="addg-empty">{loading ? t("add.loading") : t("add.choose")}</p>
          ) : (
            <>
              <div className={`addg-hero${info.banner ? "" : " made"}${info.steamAppid ? "" : " outside"}`} key={info.banner ?? info.title}>
                {info.banner && <img className="addg-banner" src={info.banner} alt="" onError={hide} />}
                {!info.banner && info.cover && (
                  <>
                    <img className="addg-blur" src={info.cover} alt="" onError={hide} />
                    <img className="addg-art" src={info.cover} alt="" onError={hide} />
                  </>
                )}
                {info.logo ? <img className="addg-logo" src={info.logo} alt={info.title} onError={hide} /> : <strong className="addg-title">{info.title}</strong>}
              </div>
              <div className="addg-body">
                <div className="addg-cover">
                  <span>{info.title}</span>
                  {info.cover && <img key={info.cover} src={info.cover} alt="" onError={hide} />}
                </div>
                <div className="addg-text">
                  <h3>{info.title}</h3>
                  {meta && <p className="addg-meta">{meta}</p>}
                  {info.description && <p>{info.description}</p>}
                  <p className="addg-chips">
                    <span>{info.steamAppid ? t("add.steam") : t("add.other")}</span>
                    <span>{info.achievements ? t("add.ach", { n: info.achievements }) : t("add.noach")}</span>
                    {info.existing && info.existing !== game?.id && <span className="warned">{t("add.already")}</span>}
                  </p>
                </div>
              </div>
            </>
          )}
          {busy && (
            <div className="addg-busy" role="status">
              <div className="spinner" aria-hidden="true" />
              <p>{t(`add.step.${step}` as "add.step.save")}</p>
            </div>
          )}
        </div>
      </div>
    </Modal>
  );
}
