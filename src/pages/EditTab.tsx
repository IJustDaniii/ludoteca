import { useState } from "react";
import { api, errText } from "../api";
import type { Game } from "../types";
import { navigate } from "../router";
import { useStore } from "../store";
import { SteamMatchDialog } from "../components/SteamMatch";
import { IgdbDialog, ImagePickerDialog } from "../components/MediaDialogs";

const list = (s: string) => s.split(",").map((x) => x.trim()).filter(Boolean);
type Kind = "cover" | "banner" | "logo";

export function EditTab({ game }: { game: Game }) {
  const { t, updateGame, toast, run, demo } = useStore();
  const local = game.platforms.includes("local");
  const snapshot = () => ({
    title: game.title,
    developer: game.developer,
    publisher: game.publisher,
    year: game.year ? String(game.year) : "",
    genres: game.genres.join(", "),
    tags: game.tags.join(", "),
    collections: game.collections.join(", "),
    description: game.description,
    notes: game.notes,
    exePath: game.exePath,
    args: game.args,
    workDir: game.workDir,
  });
  const [base, setBase] = useState(snapshot);
  const [f, setF] = useState(base);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [matching, setMatching] = useState(false);
  const [picking, setPicking] = useState<Kind | null>(null);
  const [igdb, setIgdb] = useState(false);
  const set = (k: keyof typeof f) => (e: { target: { value: string } }) => setF((p) => ({ ...p, [k]: e.target.value }));

  const save = async () => {
    // Solo se guardan los campos cambiados: así lo demás sigue sincronizándose.
    const patch: Record<string, unknown> = {};
    for (const k of Object.keys(f) as (keyof typeof f)[]) {
      if (f[k] === base[k]) continue;
      if (k === "genres" || k === "tags" || k === "collections") patch[k] = list(f[k]);
      else if (k === "year") patch[k] = Number(f.year) || 0;
      else patch[k] = f[k];
    }
    if (Object.keys(patch).length === 0) return;
    if (demo) {
      await updateGame(game.id, {
        ...(patch as Partial<Game>),
        year: patch.year !== undefined ? Number(patch.year) : game.year,
      });
    } else {
      const ok = await run(async () => {
        await api.saveEdit(game.id, patch);
        return true;
      });
      if (!ok) return;
    }
    setBase(f);
    toast(t("edit.saved"));
  };

  const browse = async () => {
    if (demo) return toast(t("demo.action"));
    try {
      const p = await api.pickExe();
      if (p) setF((x) => ({ ...x, exePath: p }));
    } catch (e) {
      toast(errText(e));
    }
  };

  const image = async (kind: Kind, clear: boolean) => {
    if (demo) return toast(t("demo.action"));
    await run(async () => {
      if (clear) await api.clearImage(game.id, kind);
      else await api.setImage(game.id, kind);
    });
  };

  const unlink = async () => {
    await run(async () => {
      await api.steamAssociate(game.id, null);
    }, true);
  };

  const remove = async () => {
    if (demo) return toast(t("demo.action"));
    const ok = await run(async () => {
      await api.deleteGame(game.id);
      return true;
    });
    if (ok) navigate("/library");
  };

  return (
    <>
    <form className="edit" onSubmit={(e) => { e.preventDefault(); void save(); }}>
      {!local && <p className="note">{t("edit.override.note")}</p>}
      <div className="grid2">
        <label>{t("edit.title")}<input value={f.title} onChange={set("title")} /></label>
        <label>{t("edit.year")}<input value={f.year} inputMode="numeric" onChange={set("year")} /></label>
        <label>{t("edit.developer")}<input value={f.developer} onChange={set("developer")} /></label>
        <label>{t("edit.publisher")}<input value={f.publisher} onChange={set("publisher")} /></label>
        <label>{t("edit.genres")}<input value={f.genres} onChange={set("genres")} /></label>
        <label>{t("edit.tags")}<input value={f.tags} onChange={set("tags")} /></label>
      </div>
      <p><button className="btn" type="button" onClick={() => (demo ? toast(t("demo.action")) : setIgdb(true))}>{t("igdb.open")}</button></p>
      <label>{t("edit.collections")}<input value={f.collections} onChange={set("collections")} /></label>
      <label>{t("edit.description")}<textarea rows={5} value={f.description} onChange={set("description")} /></label>
      <label>{t("edit.notes")}<textarea rows={3} value={f.notes} onChange={set("notes")} /></label>

      {local && (
        <>
          <label>
            {t("edit.exe")}
            <span className="manual-add">
              <input value={f.exePath} onChange={set("exePath")} style={{ flex: 1 }} />
              <button className="btn" type="button" onClick={() => void browse()}>{t("edit.browse")}</button>
            </span>
          </label>
          <div className="grid2">
            <label>{t("edit.args")}<input value={f.args} onChange={set("args")} /></label>
            <label>{t("edit.workdir")}<input value={f.workDir} onChange={set("workDir")} /></label>
          </div>
        </>
      )}

      {!game.steamOwned && (
        <>
          <h2>{t("steam.assoc")}</h2>
          <div className="field">
            <span className="muted">{game.steamAppid ? t("steam.assoc.is", { id: game.steamAppid }) : t("steam.assoc.none")}</span>
            <button className="btn" type="button" onClick={() => (demo ? toast(t("demo.action")) : setMatching(true))}>{game.steamAppid ? t("steam.assoc.change") : t("steam.assoc.pick")}</button>
            {game.steamAppid && <button className="btn link" type="button" onClick={() => void unlink()}>{t("steam.assoc.remove")}</button>}
          </div>
        </>
      )}

      <h2>{t("edit.images")}</h2>
      <div className="drops">
        {(["cover", "banner", "logo"] as const).map((k) => (
          <div key={k} className="drop">
            <strong>{t(`edit.drop.${k}`)}</strong>
            {game[k] ? <img src={game[k]} alt="" style={{ maxWidth: "100%", maxHeight: 110, borderRadius: 3 }} /> : <span className="muted small">—</span>}
            <span className="form-actions" style={{ margin: 0 }}>
              <button className="btn" type="button" onClick={() => void image(k, false)}>{t("edit.image.set")}</button>
              <button className="btn" type="button" onClick={() => (demo ? toast(t("demo.action")) : setPicking(k))}>{t("pick.open")}</button>
              {game[k] && <button className="btn link" type="button" onClick={() => void image(k, true)}>{t("edit.image.clear")}</button>}
            </span>
          </div>
        ))}
      </div>
      <p className="muted small">{t("edit.image.note")}</p>

      <div className="form-actions">
        <button className="btn primary" type="submit">{t("edit.save")}</button>
        <button className="btn" type="button" onClick={() => setF(base)}>{t("edit.reset")}</button>
        <span className="spacer" />
        {confirmDelete ? (
          <>
            <span className="muted small" style={{ maxWidth: 380 }}>{t("edit.delete.confirm")}</span>
            <button className="btn danger" type="button" onClick={() => void remove()}>{t("edit.delete.yes")}</button>
            <button className="btn" type="button" onClick={() => setConfirmDelete(false)}>{t("edit.reset")}</button>
          </>
        ) : (
          <button className="btn danger" type="button" onClick={() => setConfirmDelete(true)}>{t("edit.delete")}</button>
        )}
      </div>
    </form>
    {picking && <ImagePickerDialog game={game} kind={picking} onClose={() => setPicking(null)} />}
    {igdb && <IgdbDialog game={game} onClose={() => setIgdb(false)} />}
    {matching && <SteamMatchDialog game={game} onClose={() => setMatching(false)} />}
    </>
  );
}
