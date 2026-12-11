import { useCallback, useEffect, useState } from "react";
import { api, errText, type NetEntry } from "../api";
import { useStore } from "../store";

/** Claves opcionales de SteamGridDB e IGDB (se guardan en el Administrador de credenciales). */
export function MediaSettings() {
  const { t, toast } = useStore();
  const [st, setSt] = useState<{ sgdb: boolean; igdb: boolean } | null>(null);
  const [sg, setSg] = useState("");
  const [ig, setIg] = useState({ id: "", secret: "" });
  const refresh = useCallback(() => api.mediaStatus().then(setSt).catch(() => undefined), []);
  useEffect(() => {
    void refresh();
  }, [refresh]);
  const act = async (fn: () => Promise<void>) => {
    try {
      await fn();
    } catch (e) {
      toast(errText(e));
    }
    await refresh();
  };
  if (!st) return null;
  return (
    <div className="steam-box">
      <h3>{t("media.title")}</h3>
      <div className="field">
        <span>{t("media.sgdb")}</span>
        {st.sgdb ? (
          <>
            <span className="muted small">{t("media.saved")}</span>
            <button className="btn" onClick={() => void act(() => api.sgdbClearKey())}>{t("media.remove")}</button>
          </>
        ) : (
          <form className="manual-add" onSubmit={(e) => { e.preventDefault(); void act(async () => { await api.sgdbSetKey(sg); setSg(""); }); }}>
            <input type="password" autoComplete="off" spellCheck={false} value={sg} onChange={(e) => setSg(e.target.value)} aria-label={t("media.sgdb")} />
            <button className="btn" type="submit" disabled={sg.trim().length < 8}>{t("media.save")}</button>
          </form>
        )}
      </div>
      <p className="muted small">{t("media.sgdb.help")}</p>
      <div className="field">
        <span>IGDB</span>
        {st.igdb ? (
          <>
            <span className="muted small">{t("media.saved")}</span>
            <button className="btn" onClick={() => void act(() => api.igdbClear())}>{t("media.remove")}</button>
          </>
        ) : (
          <form className="manual-add" onSubmit={(e) => { e.preventDefault(); void act(async () => { await api.igdbSet(ig.id, ig.secret); setIg({ id: "", secret: "" }); }); }}>
            <input autoComplete="off" spellCheck={false} value={ig.id} onChange={(e) => setIg({ ...ig, id: e.target.value })} aria-label={t("media.igdb.id")} placeholder={t("media.igdb.id")} />
            <input type="password" autoComplete="off" spellCheck={false} value={ig.secret} onChange={(e) => setIg({ ...ig, secret: e.target.value })} aria-label={t("media.igdb.secret")} placeholder={t("media.igdb.secret")} />
            <button className="btn" type="submit" disabled={ig.id.trim().length < 8 || ig.secret.trim().length < 8}>{t("media.save")}</button>
          </form>
        )}
      </div>
      <p className="muted small">{t("media.igdb.help")}</p>
    </div>
  );
}

/** Registro de las últimas peticiones de red: demuestra qué se descarga y cuándo. */
export function NetLog() {
  const { t } = useStore();
  const [rows, setRows] = useState<NetEntry[] | null>(null);
  const load = useCallback(() => api.netLog(30).then(setRows).catch(() => setRows([])), []);
  useEffect(() => {
    void load();
  }, [load]);
  return (
    <div>
      <button className="btn" onClick={() => void load()}>{t("net.refresh")}</button>
      {rows && rows.length === 0 && <p className="muted small">{t("net.empty")}</p>}
      {rows && rows.length > 0 && (
        <table className="net-log">
          <thead><tr><th>Hora</th><th>Servidor</th><th>Tipo</th><th>Estado</th><th>Bytes</th></tr></thead>
          <tbody>
            {rows.map((r, i) => (
              <tr key={i}><td>{new Date(r.ts).toLocaleTimeString()}</td><td>{r.host}</td><td>{r.kind}</td><td>{r.status || "—"}</td><td>{r.bytes}</td></tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
