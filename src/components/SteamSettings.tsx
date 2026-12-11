import { useCallback, useEffect, useState } from "react";
import { api, errText, type SteamStatus } from "../api";
import { useStore } from "../store";
import { formatRelative } from "../lib/format";

/** Ajustes de Steam: clave de la Web API (almacén de credenciales), conexión por navegador y sincronización. */
export function SteamSettings() {
  const { t, toast, reload, prefs } = useStore();
  const [st, setSt] = useState<SteamStatus | null>(null);
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState<string | null>(null);

  const refresh = useCallback(() => api.steamStatus().then(setSt).catch(() => undefined), []);
  useEffect(() => {
    void refresh();
  }, [refresh]);

  const act = async (name: string, fn: () => Promise<void>) => {
    setBusy(name);
    try {
      await fn();
    } catch (e) {
      toast(errText(e));
    }
    setBusy(null);
    await refresh();
  };

  const saveKey = () =>
    act("key", async () => {
      await api.steamSetKey(key);
      setKey("");
      toast(t("steam.key.saved"));
    });

  const login = () =>
    act("login", async () => {
      await api.steamLogin();
    });

  const sync = () =>
    act("sync", async () => {
      const r = await api.steamSync();
      await reload();
      toast(t("steam.synced", { added: r.added, updated: r.updated }));
    });

  const catalog = () =>
    act("catalog", async () => {
      const n = await api.steamApplistSync();
      toast(t("steam.catalog.done", { n }));
    });

  if (!st) return null;
  return (
    <div className="steam-box">
      <p className="warn">{t("steam.privacy")}</p>

      <div className="field">
        <span>{t("steam.key")}</span>
        {st.hasKey ? (
          <>
            <span className="muted small">{t("steam.key.set")}</span>
            <button className="btn" onClick={() => void act("clear", () => api.steamClearKey())}>{t("steam.key.remove")}</button>
          </>
        ) : (
          <form className="manual-add" onSubmit={(e) => { e.preventDefault(); void saveKey(); }}>
            <input type="password" autoComplete="off" spellCheck={false} value={key} onChange={(e) => setKey(e.target.value)} aria-label={t("steam.key")} placeholder="••••••••••••••••••••••••••••••••" />
            <button className="btn" type="submit" disabled={busy !== null || key.trim().length === 0}>{t("steam.key.save")}</button>
          </form>
        )}
      </div>
      {!st.hasKey && <p className="muted small">{t("steam.key.help")}</p>}

      <div className="field">
        <span>{st.steamId ? t("steam.connected", { id: st.steamId }) : t("steam.title")}</span>
        {st.steamId ? (
          <button className="btn" onClick={() => void act("logout", () => api.steamLogout())}>{t("steam.disconnect")}</button>
        ) : (
          <button className="btn" disabled={busy !== null} onClick={() => void login()}>{busy === "login" ? t("steam.waiting") : t("steam.connect")}</button>
        )}
      </div>

      <div className="field">
        <button className="btn primary" disabled={busy !== null || !st.hasKey || !st.steamId} onClick={() => void sync()}>{busy === "sync" ? t("steam.working") : t("steam.sync")}</button>
        <span className="muted small">{st.syncedAt ? t("steam.lastsync", { when: formatRelative(st.syncedAt, prefs.lang) }) : t("steam.never")}</span>
      </div>

      <div className="field">
        <span>{t("steam.catalog")}</span>
        <button className="btn" disabled={busy !== null || !st.hasKey} onClick={() => void catalog()}>{busy === "catalog" ? t("steam.working") : t("steam.catalog.download")}</button>
        <span className="muted small">{st.applistSize > 0 ? t("steam.catalog.size", { n: st.applistSize }) : ""}</span>
      </div>
      <p className="muted small">{t("steam.catalog.help")}</p>
    </div>
  );
}
