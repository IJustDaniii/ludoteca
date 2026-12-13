import { useEffect, useState } from "react";
import { api, errText, type IgdbSuggestion, type ImageOptions } from "../api";
import type { Game } from "../types";
import { useStore } from "../store";
import { forgetRemote } from "../lib/remoteImage";
import { Modal } from "./bits";

type Kind = "cover" | "banner" | "logo";

/** Elegir una imagen de internet (tienda o SteamGridDB). Nada cambia hasta que el usuario pulsa una. */
export function ImagePickerDialog({ game, kind, onClose }: { game: Game; kind: Kind; onClose: () => void }) {
  const { t, toast, reload } = useStore();
  const [opts, setOpts] = useState<ImageOptions | null>(null);
  const [busy, setBusy] = useState(false);
  const [hasKey, setHasKey] = useState(true);

  useEffect(() => {
    api.imageOptions(game.id, kind).then(setOpts).catch((e) => { toast(errText(e)); onClose(); });
    api.mediaStatus().then((s) => setHasKey(s.sgdb)).catch(() => undefined);
  }, [game.id, kind, toast, onClose]);

  const use = async (url: string) => {
    setBusy(true);
    try {
      await api.imageChoose(game.id, kind, url);
      forgetRemote(game.id);
      await reload();
      toast(t("pick.done"));
      onClose();
    } catch (e) {
      toast(errText(e));
    }
    setBusy(false);
  };
  const reset = async () => {
    setBusy(true);
    try {
      await api.imageUnchoose(game.id, kind);
      forgetRemote(game.id);
      await reload();
      onClose();
    } catch (e) {
      toast(errText(e));
    }
    setBusy(false);
  };

  return (
    <Modal title={t("pick.title", { kind: t(`edit.drop.${kind}`) })} onClose={onClose} wide>
      {!opts ? (
        <p className="muted">{t("steam.working")}</p>
      ) : (
        <>
          {opts.store.length > 0 && (
            <>
              <h3>{t("pick.store")}</h3>
              <div className="img-grid">
                {opts.store.map((u) => (
                  <button key={u} className="img-opt" disabled={busy} onClick={() => void use(u)} aria-label={t("pick.use")}>
                    <img src={u} alt="" loading="lazy" onError={(e) => { (e.target as HTMLImageElement).style.visibility = "hidden"; }} />
                    {t("pick.use")}
                  </button>
                ))}
              </div>
            </>
          )}
          {opts.grid.length > 0 && (
            <>
              <h3>{t("pick.grid", { name: opts.gridName ?? "" })}</h3>
              <div className="img-grid">
                {opts.grid.map((a) => (
                  <button key={a.url} className="img-opt" disabled={busy} onClick={() => void use(a.url)} aria-label={t("pick.use")}>
                    <img src={a.thumb} alt="" loading="lazy" />
                    {a.width}×{a.height} · {a.author}
                  </button>
                ))}
              </div>
            </>
          )}
          {!hasKey && <p className="muted small">{t("pick.nogrid")}</p>}
          {opts.current && game.steamAppid && <button className="btn link" disabled={busy} onClick={() => void reset()}>{t("pick.default")}</button>}
        </>
      )}
    </Modal>
  );
}

/** Datos sugeridos por IGDB: se aplican como ediciones solo si el usuario lo confirma. */
export function IgdbDialog({ game, onClose }: { game: Game; onClose: () => void }) {
  const { t, toast, run } = useStore();
  const [query, setQuery] = useState(game.title);
  const [list, setList] = useState<IgdbSuggestion[] | null>(null);
  const [busy, setBusy] = useState(false);

  const search = async () => {
    setBusy(true);
    try {
      setList(await api.igdbSearch(query));
    } catch (e) {
      toast(errText(e));
    }
    setBusy(false);
  };
  useEffect(() => {
    void search();
    // Una sola búsqueda al abrir; después, con el botón.
  }, []);

  const apply = async (s: IgdbSuggestion) => {
    const patch: Record<string, unknown> = {};
    if (s.summary) patch.description = s.summary;
    if (s.developer) patch.developer = s.developer;
    if (s.publisher) patch.publisher = s.publisher;
    if (s.year) patch.year = s.year;
    if (s.genres.length) patch.genres = s.genres;
    const ok = await run(async () => {
      await api.saveEdit(game.id, patch);
      if (s.cover && !game.cover) await api.imageChoose(game.id, "cover", s.cover).catch(() => undefined);
      return true;
    });
    if (ok) {
      toast(t("igdb.applied"));
      onClose();
    }
  };

  return (
    <Modal title={t("igdb.title")} onClose={onClose} wide>
      <form className="manual-add" onSubmit={(e) => { e.preventDefault(); void search(); }}>
        <input value={query} onChange={(e) => setQuery(e.target.value)} aria-label={t("igdb.search")} />
        <button className="btn" type="submit" disabled={busy}>{busy ? t("steam.working") : t("igdb.search")}</button>
      </form>
      {list && list.length === 0 && <p className="muted">{t("igdb.none")}</p>}
      {(list ?? []).map((s) => (
        <div key={s.id} className="meta-pick">
          <strong>{s.name} {s.year ? <span className="muted">({s.year})</span> : null}</strong>
          <span className="muted small">{[s.developer, s.genres.join(", ")].filter(Boolean).join(" · ")}</span>
          <span className="small">{s.summary.slice(0, 220)}{s.summary.length > 220 ? "…" : ""}</span>
          <span><button className="btn" disabled={busy} onClick={() => void apply(s)}>{t("igdb.apply")}</button></span>
        </div>
      ))}
    </Modal>
  );
}
