import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { isTauri, useUpdater } from "../useUpdater";
import { forgetAll } from "../lib/remoteImage";
import { api, errText } from "../api";
import { useStore, type DemoState } from "../store";
import { EpicSettings } from "../components/EpicSettings";
import { DuplicatesDialog } from "../components/Duplicates";
import { MediaSettings, NetLog } from "../components/MediaSettings";
import { formatRelative } from "../lib/format";
import { SteamSettings } from "../components/SteamSettings";

const DEMO_CACHE_USED_MB = 212;

export function Settings() {
  const { t, prefs, setPrefs, demoState, setDemoState, toast, demo, reload } = useStore();
  const [dataDir, setDataDir] = useState("");
  const upd = useUpdater();
  const [version, setVersion] = useState("");

  useEffect(() => {
    if (isTauri()) void getVersion().then(setVersion);
    else setVersion("dev");
    if (!demo) void api.info().then((i) => setDataDir(i.dataDir)).catch(() => undefined);
  }, [demo]);

  const exportBackup = async () => {
    if (demo) return soon();
    try {
      const p = await api.exportBackup();
      if (p) toast(t("settings.data.exported", { path: p }));
    } catch (e) {
      toast(errText(e));
    }
  };
  const importBackup = async () => {
    if (demo) return soon();
    try {
      const info = await api.importBackup();
      if (info) {
        await reload();
        toast(t("settings.data.imported", { info }));
      }
    } catch (e) {
      toast(errText(e));
    }
  };

  const soon = () => toast(t("toast.soon"));
  const [cache, setCache] = useState<{ files: number; bytes: number } | null>(null);
  const [lastSync, setLastSync] = useState<string | null>(null);
  const [syncing, setSyncing] = useState(false);
  const [dups, setDups] = useState(false);
  const [prefetching, setPrefetching] = useState(false);
  const prefetch = async () => {
    setPrefetching(true);
    try {
      const r = await api.preload();
      forgetAll();
      await reload();
      await refreshCache();
      if (r) toast(t("images.all.done", { a: r.achievements, i: r.images }));
    } catch (e) {
      toast(errText(e));
    }
    setPrefetching(false);
  };
  const refreshCache = () => api.cacheStats().then(setCache).catch(() => undefined);

  useEffect(() => {
    if (demo) return;
    void refreshCache();
    void api.getSettings().then((s) => setLastSync(s["last_sync_all"] ?? null)).catch(() => undefined);
  }, [demo]);

  // El presupuesto de la caché se aplica en el servidor poco después de soltar el control.
  useEffect(() => {
    if (demo) return;
    const h = window.setTimeout(() => { void api.cacheBudget(prefs.cacheMb).then(refreshCache).catch(() => undefined); }, 500);
    return () => window.clearTimeout(h);
  }, [demo, prefs.cacheMb]);

  const syncNow = async () => {
    if (demo) return soon();
    setSyncing(true);
    try {
      const r = await api.syncAll(true);
      await reload();
      const s = await api.getSettings();
      setLastSync(s["last_sync_all"] ?? null);
      toast(r.errors.length ? r.errors.join(" · ") : t("settings.sync.done"));
    } catch (e) {
      toast(errText(e));
    }
    setSyncing(false);
  };
  const clearCache = async () => {
    if (demo) return toast(t("toast.cleared"));
    try {
      await api.cacheClear();
      await refreshCache();
      toast(t("toast.cleared"));
    } catch (e) {
      toast(errText(e));
    }
  };
  const usedMb = demo ? DEMO_CACHE_USED_MB : (cache?.bytes ?? 0) / (1024 * 1024);
  const usedPct = Math.min(100, (usedMb / prefs.cacheMb) * 100);

  return (
    <div className="page settings">
      <h1>{t("settings.title")}</h1>

      <section>
        <h2>{t("settings.appearance")}</h2>
        <div className="field">
          <span>{t("settings.theme")}</span>
          <div className="seg" role="group">
            <button className={prefs.theme === "dark" ? "on" : ""} aria-pressed={prefs.theme === "dark"} onClick={() => setPrefs({ theme: "dark" })}>{t("settings.theme.dark")}</button>
            <button className={prefs.theme === "light" ? "on" : ""} aria-pressed={prefs.theme === "light"} onClick={() => setPrefs({ theme: "light" })}>{t("settings.theme.light")}</button>
          </div>
        </div>
        <div className="field">
          <span>{t("settings.language")}</span>
          <div className="seg" role="group">
            <button className={prefs.lang === "es" ? "on" : ""} aria-pressed={prefs.lang === "es"} onClick={() => setPrefs({ lang: "es" })}>Español</button>
            <button className={prefs.lang === "en" ? "on" : ""} aria-pressed={prefs.lang === "en"} onClick={() => setPrefs({ lang: "en" })}>English</button>
          </div>
        </div>
      </section>

      <section>
        <h2>{t("settings.updates")}</h2>
        <div className="field"><span>{t("settings.version")}</span><strong>{version}</strong></div>
        <label className="field">
          <span>{t("settings.updates.auto")}</span>
          <input type="checkbox" checked={upd.auto} onChange={(e) => upd.setAuto(e.target.checked)} />
        </label>
        <div className="field">
          <button className="btn" disabled={upd.busy} onClick={() => void upd.check(true)}>{t("settings.updates.check")}</button>
          <span className="muted">
            {!isTauri() ? t("settings.updates.desktop") : upd.upToDate ? t("settings.updates.latest") : upd.error ? `${t("settings.updates.failed")}: ${upd.error}` : ""}
          </span>
        </div>
        {upd.info?.notes && (
          <>
            <h3>{t("settings.updates.notes", { v: upd.info.version })}</h3>
            <pre className="notes">{upd.info.notes}</pre>
          </>
        )}
      </section>

      <section>
        <h2>{t("settings.sync")}</h2>
        <div className="field">
          <span>{t("settings.sync.every")}</span>
          <select value={prefs.syncHours} onChange={(e) => { const n = Number(e.target.value); setPrefs({ syncHours: n }); if (!demo) void api.setSetting("syncHours", String(n)).catch(() => undefined); }}>
            {[1, 3, 6, 12, 24].map((n) => <option key={n} value={n}>{t("settings.sync.hours", { n })}</option>)}
          </select>
        </div>
        <div className="field">
          <button className="btn" disabled={syncing} onClick={() => void syncNow()}>{syncing ? t("steam.working") : t("settings.sync.now")}</button>
          <span className="muted">{demo ? t("settings.sync.never") : lastSync ? t("steam.lastsync", { when: formatRelative(lastSync, prefs.lang) }) : t("settings.sync.never")}</span>
        </div>
      </section>

      <section>
        <h2>{t("settings.cache")}</h2>
        <div className="field">
          <span>{t("settings.cache.budget")}</span>
          <input type="range" min={100} max={5000} step={100} value={prefs.cacheMb} aria-label={t("settings.cache.budget")} onChange={(e) => setPrefs({ cacheMb: Number(e.target.value) })} />
          <strong>{prefs.cacheMb} MB</strong>
        </div>
        <div className="progress"><div className="progress-fill" style={{ width: `${usedPct}%` }} /></div>
        <p className="muted small">{t("settings.cache.usage", { used: Math.round(usedMb), budget: prefs.cacheMb })}</p>
        {!demo && (
          <p>
            <button className="btn" disabled={prefetching} onClick={() => void prefetch()}>{prefetching ? t("steam.working") : t("images.all")}</button>
            <span className="muted small"> {t("images.all.help")}</span>
          </p>
        )}
        <button className="btn" onClick={() => void clearCache()}>{t("settings.cache.clear")}</button>
        <p className="muted small">{t("settings.cache.note")}</p>
      </section>

      <section>
        <h2>{t("settings.startup")}</h2>
        <label className="field">
          <span>{t("settings.startup.minimized")}</span>
          <input type="checkbox" checked={prefs.startMinimized} onChange={(e) => setPrefs({ startMinimized: e.target.checked })} />
        </label>
        <label className="field">
          <span>{t("settings.tray")}</span>
          <input type="checkbox" checked={prefs.closeToTray} onChange={(e) => setPrefs({ closeToTray: e.target.checked })} />
        </label>
        <p className="muted small">{t("settings.tray.help")}</p>
      </section>

      <section>
        <h2>{t("settings.accounts")}</h2>
        {demo ? (
          <div className="field">
            <span>{t("settings.accounts.steam")}</span>
            <span className="muted small">{t("demo.action")}</span>
          </div>
        ) : (
          <SteamSettings />
        )}
        {demo ? null : <EpicSettings />}
        {demo ? null : <MediaSettings />}
        {(demo ? (["epic", "sgdb"] as const) : []).map((k) => (
          <div key={k} className="field">
            <span>{t(`settings.accounts.${k}`)}</span>
            <button className="btn" onClick={soon}>{t("settings.accounts.connect")}</button>
            <span className="muted small">{t("settings.accounts.soon")}</span>
          </div>
        ))}
      </section>

      {!demo && (
        <section>
          <h2>{t("net.title")}</h2>
          <p className="muted small">{t("net.help")}</p>
          <NetLog />
        </section>
      )}

      <section>
        <h2>{t("settings.data")}</h2>
        {!demo && <div className="field"><button className="btn" onClick={() => setDups(true)}>{t("dups.open")}</button></div>}
        <div className="field">
          <button className="btn" onClick={() => void exportBackup()}>{t("settings.data.export")}</button>
          <button className="btn" onClick={() => void importBackup()}>{t("settings.data.import")}</button>
        </div>
        <div className="field">
          <span>{t("settings.data.folder")}</span>
          <code className="muted small">{demo ? "—" : dataDir}</code>
        </div>
      </section>

      <section>
        <h2>{t("settings.demo")}</h2>
        <p className="muted small">{t("settings.demo.text")}</p>
        <div className="seg" role="group">
          {(["normal", "loading", "empty", "error"] as DemoState[]).map((s) => (
            <button key={s} className={demoState === s ? "on" : ""} aria-pressed={demoState === s} onClick={() => setDemoState(s)}>{t(`settings.demo.${s}`)}</button>
          ))}
        </div>
      </section>

      <section>
        <h2>{t("settings.keys")}</h2>
        <dl className="keys">
          <dt><kbd>/</kbd> · <kbd>Ctrl</kbd>+<kbd>K</kbd></dt><dd>{t("settings.keys.search")}</dd>
          <dt><kbd>←</kbd><kbd>↑</kbd><kbd>→</kbd><kbd>↓</kbd></dt><dd>{t("settings.keys.arrows")}</dd>
          <dt><kbd>Enter</kbd></dt><dd>{t("settings.keys.open")}</dd>
          <dt><kbd>Esc</kbd></dt><dd>{t("settings.keys.back")}</dd>
        </dl>
      </section>
      {dups && <DuplicatesDialog onClose={() => setDups(false)} />}
    </div>
  );
}
