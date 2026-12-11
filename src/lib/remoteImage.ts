import { useEffect, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { api } from "../api";

type Kind = "cover" | "banner" | "logo" | "icon";

// Imágenes ya resueltas en esta sesión (clave: juego/tipo). null = no hay (se dibuja la portada generada).
const done = new Map<string, string | null>();
const waiting = new Map<string, Promise<string | null>>();
let active = 0;
const queue: (() => void)[] = [];
const MAX_PARALLEL = 3;

function acquire(): Promise<void> {
  if (active < MAX_PARALLEL) {
    active++;
    return Promise.resolve();
  }
  return new Promise((res) => queue.push(() => { active++; res(); }));
}
function release() {
  active--;
  queue.shift()?.();
}

export function forgetRemote(id: string) {
  for (const k of ["cover", "banner", "logo", "icon"]) done.delete(`${id}/${k}`);
}

async function load(id: string, kind: Kind): Promise<string | null> {
  const key = `${id}/${kind}`;
  if (done.has(key)) return done.get(key) ?? null;
  const pending = waiting.get(key);
  if (pending) return pending;
  const p = (async () => {
    await acquire();
    try {
      const path = await api.imageGet(id, kind);
      const src = path ? convertFileSrc(path) : null;
      done.set(key, src);
      return src;
    } catch {
      done.set(key, null);
      return null;
    } finally {
      release();
      waiting.delete(key);
    }
  })();
  waiting.set(key, p);
  return p;
}

/** Imagen remota de un juego (portada, fondo o logo), bajada solo cuando se va a ver y guardada en la caché. */
export function useRemoteImage(id: string, kind: Kind, enabled: boolean): string | null {
  const key = `${id}/${kind}`;
  const [src, setSrc] = useState<string | null>(done.get(key) ?? null);
  useEffect(() => {
    if (!enabled) {
      setSrc(null);
      return;
    }
    let off = false;
    void load(id, kind).then((s) => { if (!off) setSrc(s); });
    return () => { off = true; };
  }, [id, kind, enabled]);
  return enabled ? src : null;
}
