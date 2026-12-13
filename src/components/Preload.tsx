import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, inTauri, type SyncProgress } from "../api";
import { useStore } from "../store";
import { G16 } from "./glyphs";

/** Pantalla de carga de la primera vez: enseña cuánto queda y deja entrar sin esperar. */
export function PreloadScreen({ onSkip }: { onSkip: () => void }) {
  const { t } = useStore();
  const [job, setJob] = useState<SyncProgress>({ task: "preload", phase: "library", done: 0, total: 0 });

  useEffect(() => {
    if (!inTauri()) return;
    let off: (() => void) | undefined;
    let gone = false;
    void api.onSyncProgress((p) => { if (p.task === "preload") setJob(p); }).then((u) => { if (gone) u(); else off = u; });
    return () => { gone = true; off?.(); };
  }, []);

  const pct = job.total > 1 ? Math.round((job.done / job.total) * 100) : 0;
  return (
    <div className="preload" role="dialog" aria-modal="true" aria-label={t("preload.title")}>
      <div className="preload-top winctl" data-tauri-drag-region>
        <button className="flat wb" aria-label={t("win.min")} onClick={() => { if (inTauri()) void getCurrentWindow().minimize(); }}><G16 name="min" size={12} /></button>
        <button className="flat wb close" aria-label={t("win.close")} onClick={() => { if (inTauri()) void getCurrentWindow().close(); }}><G16 name="close" size={12} /></button>
      </div>
      <div className="preload-body">
        <h1>{t("preload.title")}</h1>
        <p>{t("preload.help")}</p>
        <div className="preload-bar" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct}><i style={{ width: `${pct}%` }} /></div>
        <p>{t(`preload.${job.phase ?? "library"}`)}{job.total > 1 ? ` · ${job.done} de ${job.total}` : "…"}</p>
        <button className="preload-skip" onClick={onSkip}>{t("preload.skip")}</button>
      </div>
    </div>
  );
}
