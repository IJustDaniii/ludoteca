import { useState } from "react";
import type { Game } from "../types";
import { useStore } from "../store";

const list = (s: string) => s.split(",").map((x) => x.trim()).filter(Boolean);

export function EditTab({ game }: { game: Game }) {
  const { t, updateGame, toast } = useStore();
  const local = game.platforms.includes("local");
  const initial = () => ({
    title: game.title,
    developer: game.developer,
    publisher: game.publisher,
    year: String(game.year),
    genres: game.genres.join(", "),
    tags: game.tags.join(", "),
    description: game.description,
    notes: game.notes,
    exePath: game.exePath,
    args: game.args,
    workDir: game.workDir,
  });
  const [f, setF] = useState(initial);
  const set = (k: keyof typeof f) => (e: { target: { value: string } }) => setF((p) => ({ ...p, [k]: e.target.value }));

  const save = () => {
    updateGame(game.id, {
      title: f.title.trim() || game.title,
      developer: f.developer,
      publisher: f.publisher,
      year: Number(f.year) || game.year,
      genres: list(f.genres),
      tags: list(f.tags),
      description: f.description,
      notes: f.notes,
      ...(local ? { exePath: f.exePath, args: f.args, workDir: f.workDir } : {}),
    });
    toast(t("edit.saved"));
  };

  return (
    <form className="edit" onSubmit={(e) => { e.preventDefault(); save(); }}>
      {!local && <p className="note">{t("edit.override.note")}</p>}
      <div className="grid2">
        <label>{t("edit.title")}<input value={f.title} onChange={set("title")} /></label>
        <label>{t("edit.year")}<input value={f.year} inputMode="numeric" onChange={set("year")} /></label>
        <label>{t("edit.developer")}<input value={f.developer} onChange={set("developer")} /></label>
        <label>{t("edit.publisher")}<input value={f.publisher} onChange={set("publisher")} /></label>
        <label>{t("edit.genres")}<input value={f.genres} onChange={set("genres")} /></label>
        <label>{t("edit.tags")}<input value={f.tags} onChange={set("tags")} /></label>
      </div>
      <label>{t("edit.description")}<textarea rows={5} value={f.description} onChange={set("description")} /></label>
      <label>{t("edit.notes")}<textarea rows={3} value={f.notes} onChange={set("notes")} /></label>

      {local && (
        <>
          <label>{t("edit.exe")}<input value={f.exePath} onChange={set("exePath")} /></label>
          <div className="grid2">
            <label>{t("edit.args")}<input value={f.args} onChange={set("args")} /></label>
            <label>{t("edit.workdir")}<input value={f.workDir} onChange={set("workDir")} /></label>
          </div>
        </>
      )}

      <h2>{t("edit.images")}</h2>
      <div className="drops">
        {(["cover", "banner", "logo"] as const).map((k) => (
          <div key={k} className="drop" aria-disabled="true">
            <strong>{t(`edit.drop.${k}`)}</strong>
            <span className="muted small">{t("edit.drop")}</span>
          </div>
        ))}
      </div>
      <p className="muted small">{t("edit.drop.note")}</p>

      <div className="form-actions">
        <button className="btn primary" type="submit">{t("edit.save")}</button>
        <button className="btn" type="button" onClick={() => setF(initial())}>{t("edit.reset")}</button>
      </div>
    </form>
  );
}
