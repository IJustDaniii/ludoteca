import { useCallback, useEffect, useState } from "react";
import { api, errText, type EpicStatus } from "../api";
import { useStore } from "../store";
import { formatRelative } from "../lib/format";

/** Ajustes de Epic: opcional, aislado y con aviso. El inicio de sesión se hace en el navegador. */
export function EpicSettings() {
  const { t, toast, reload, prefs } = useStore();
  const [st, setSt] = useState<EpicStatus | null>(null);
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState<string | null>(null);

  const refresh = useCallback(() => api.epicStatus().then(setSt).catch(() => undefined), []);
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

  if (!st) return null;
  return (
    <div className="steam-box">
      <label className="field">
        <span>{t("epic.enable")}</span>
        <input type="checkbox" checked={st.enabled} disabled={busy !== null} onChange={(e) => void act("enable", () => api.epicSetEnabled(e.target.checked))} />
      </label>
      <p className="warn">{t("epic.warn")}</p>
      {st.enabled && (
        <>
          {!st.installed ? (
            <div className="field">
              <button className="btn" disabled={busy !== null} onClick={() => void act("install", () => api.epicInstall())}>{busy === "install" ? t("steam.working") : t("epic.install", { v: st.version })}</button>
              <span className="muted small">{t("epic.install.help")}</span>
            </div>
          ) : (
            <p className="muted small">{t("epic.installed", { v: st.version })}</p>
          )}
          {st.installed && !st.loggedIn && (
            <>
              <div className="field">
                <button className="btn" disabled={busy !== null} onClick={() => void act("open", () => api.epicOpenLogin())}>{t("epic.login.open")}</button>
              </div>
              <form className="manual-add" onSubmit={(e) => { e.preventDefault(); void act("login", async () => { await api.epicLogin(code); setCode(""); }); }}>
                <input value={code} onChange={(e) => setCode(e.target.value)} autoComplete="off" spellCheck={false} aria-label={t("epic.login.paste")} placeholder={t("epic.login.paste")} />
                <button className="btn" type="submit" disabled={busy !== null || code.trim().length < 32}>{t("epic.login.go")}</button>
              </form>
              <p className="muted small">{t("epic.login.help")}</p>
            </>
          )}
          {st.loggedIn && (
            <>
              <div className="field">
                <span className="muted small">{t("epic.loggedin")}</span>
                <button className="btn" disabled={busy !== null} onClick={() => void act("logout", () => api.epicLogout())}>{t("epic.logout")}</button>
              </div>
              <div className="field">
                <button className="btn primary" disabled={busy !== null} onClick={() => void act("sync", async () => { const r = await api.epicSync(); await reload(); toast(t("epic.synced", { added: r.added, updated: r.updated })); })}>{busy === "sync" ? t("steam.working") : t("epic.sync")}</button>
                <span className="muted small">{st.syncedAt ? t("steam.lastsync", { when: formatRelative(st.syncedAt, prefs.lang) }) : t("steam.never")}</span>
              </div>
            </>
          )}
          <p className="muted small">{t("epic.nohours")}</p>
        </>
      )}
    </div>
  );
}
