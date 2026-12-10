import { createContext, useCallback, useContext, useEffect, useState } from "react";
import { CHECK_INTERVAL_MS, checkForUpdates, getAutoUpdate, setAutoUpdate, type UpdateInfo } from "./updater";

export const isTauri = (): boolean => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export interface UpdaterState {
  info: UpdateInfo | null;
  error: string;
  busy: boolean;
  /** true tras una comprobación manual que no encontró nada. */
  upToDate: boolean;
  auto: boolean;
  setAuto: (v: boolean) => void;
  check: (manual: boolean) => Promise<void>;
}

export function useUpdaterState(): UpdaterState {
  const [info, setInfo] = useState<UpdateInfo | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [upToDate, setUpToDate] = useState(false);
  const [auto, setAutoState] = useState(getAutoUpdate());

  const check = useCallback(async (manual: boolean) => {
    if (!isTauri() || (!manual && !getAutoUpdate())) return;
    setBusy(true);
    setError("");
    setUpToDate(false);
    try {
      const found = await checkForUpdates(true);
      setInfo(found);
      if (manual && !found) setUpToDate(true);
    } catch (e) {
      if (manual) setError(String(e));
    } finally {
      setBusy(false);
    }
  }, []);

  // Al arrancar y cada 12 h mientras la app está abierta. Sin más temporizadores.
  useEffect(() => {
    void check(false);
    const id = window.setInterval(() => void check(false), CHECK_INTERVAL_MS);
    return () => window.clearInterval(id);
  }, [check]);

  const setAuto = useCallback((v: boolean) => {
    setAutoUpdate(v);
    setAutoState(v);
  }, []);

  return { info, error, busy, upToDate, auto, setAuto, check };
}

export const UpdaterContext = createContext<UpdaterState | null>(null);

export function useUpdater(): UpdaterState {
  const u = useContext(UpdaterContext);
  if (!u) throw new Error("UpdaterContext ausente");
  return u;
}
