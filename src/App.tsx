import { useCallback, useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import {
  CHECK_INTERVAL_MS,
  checkForUpdates,
  getAutoUpdate,
  installUpdate,
  setAutoUpdate,
  type UpdateInfo,
} from "./updater";

export function App() {
  const [version, setVersion] = useState("");
  const [auto, setAuto] = useState(getAutoUpdate());
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [status, setStatus] = useState("");
  const [busy, setBusy] = useState(false);

  const check = useCallback(async (manual: boolean) => {
    if (!manual && !getAutoUpdate()) return;
    setBusy(true);
    try {
      const info = await checkForUpdates(true);
      setUpdate(info);
      if (manual) setStatus(info ? "" : "Estás en la última versión.");
    } catch (e) {
      if (manual) setStatus(`No se pudo comprobar: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  }, []);

  useEffect(() => {
    void getVersion().then(setVersion);
    void check(false);
    const id = window.setInterval(() => void check(false), CHECK_INTERVAL_MS);
    return () => window.clearInterval(id);
  }, [check]);

  return (
    <main className="app">
      <h1>Ludoteca</h1>
      <p className="muted">Versión {version} · Tu biblioteca de juegos, en un solo sitio</p>

      {update?.ready && (
        <div className="banner" role="status">
          <strong>Actualización lista</strong>
          <span>Ludoteca {update.version} se instalará al cerrar la app.</span>
          <button onClick={() => void installUpdate(true)}>Reiniciar</button>
        </div>
      )}

      <section>
        <h2>Actualizaciones</h2>
        <label>
          <input
            type="checkbox"
            checked={auto}
            onChange={(e) => {
              setAuto(e.target.checked);
              setAutoUpdate(e.target.checked);
            }}
          />{" "}
          Actualizar automáticamente
        </label>
        <p>
          <button disabled={busy} onClick={() => void check(true)}>
            Buscar actualizaciones
          </button>{" "}
          <span className="muted">{status}</span>
        </p>
        {update?.notes && (
          <>
            <h3>Novedades de {update.version}</h3>
            <pre className="notes">{update.notes}</pre>
          </>
        )}
      </section>
    </main>
  );
}
