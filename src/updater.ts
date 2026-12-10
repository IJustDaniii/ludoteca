import { invoke } from "@tauri-apps/api/core";

export interface UpdateInfo {
  version: string;
  notes: string | null;
  ready: boolean;
}

/** Cada cuánto se busca una versión nueva mientras la app está abierta. */
export const CHECK_INTERVAL_MS = 12 * 60 * 60 * 1000;

const AUTO_KEY = "ludoteca.autoUpdate";

export function getAutoUpdate(): boolean {
  return localStorage.getItem(AUTO_KEY) !== "false";
}

export function setAutoUpdate(value: boolean): void {
  localStorage.setItem(AUTO_KEY, String(value));
}

/** Comprueba; si `download` es true, descarga en segundo plano. */
export function checkForUpdates(download: boolean): Promise<UpdateInfo | null> {
  return invoke<UpdateInfo | null>("check_for_updates", { download });
}

export function installUpdate(restart: boolean): Promise<void> {
  return invoke("install_update", { restart });
}
