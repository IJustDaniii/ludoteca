// Datos que rodean a la biblioteca (noticias, amigos, DLC, perfil, estado local de Steam).
// En la app vienen del backend; en el navegador de desarrollo se pueden inyectar con
// window.__LUDOTECA_FIXTURE__ para probar y comparar pantallas sin tocar datos reales.
import { useEffect, useState } from "react";
import { api, demoCount, inTauri, type Dlc, type Friends, type LocalSteam, type NewsEvent, type Person } from "../api";
import type { Game } from "../types";

export interface Fixture {
  games?: Game[];
  profile?: Person;
  local?: LocalSteam;
  friendCounts?: Record<string, number>;
  events?: Record<string, NewsEvent[]>;
  friends?: Record<string, Friends>;
  dlc?: Record<string, Dlc[]>;
}

export function fixture(): Fixture | undefined {
  if (typeof window === "undefined" || demoCount() === null) return undefined;
  return (window as unknown as { __LUDOTECA_FIXTURE__?: Fixture }).__LUDOTECA_FIXTURE__;
}

function useLoad<T>(key: string, fallback: T, sample: (f: Fixture) => T | undefined, load: () => Promise<T>): T {
  const [state, setState] = useState<{ key: string; value: T } | null>(null);
  useEffect(() => {
    const f = fixture();
    if (f || demoCount() !== null || !inTauri()) {
      setState({ key, value: (f && sample(f)) ?? fallback });
      return;
    }
    let off = false;
    load().then((value) => { if (!off) setState({ key, value }); }).catch(() => undefined);
    return () => { off = true; };
    // Solo se vuelve a pedir cuando cambia la clave.
  }, [key]);
  return state?.key === key ? state.value : fallback;
}

const NO_EVENTS: NewsEvent[] = [];
const NO_DLC: Dlc[] = [];
const NO_LOCAL: LocalSteam = { queued: [], cloud: [], downloaded: 0 };
const NO_COUNTS: Record<string, number> = {};

export const useEvents = (id: string) => useLoad<NewsEvent[]>(`events/${id}`, NO_EVENTS, (f) => f.events?.[id], () => api.gameEvents(id));
export const useFriends = (id: string) => useLoad<Friends | null>(`friends/${id}`, null, (f) => f.friends?.[id], () => api.gameFriends(id));
export const useDlc = (id: string) => useLoad<Dlc[]>(`dlc/${id}`, NO_DLC, (f) => f.dlc?.[id], () => api.gameDlc(id));
export const useProfile = () => useLoad<Person | null>("profile", null, (f) => f.profile, () => api.steamProfile());
export const useLocalSteam = () => useLoad<LocalSteam>("local", NO_LOCAL, (f) => f.local, () => api.steamLocal());
export const useFriendCounts = () => useLoad<Record<string, number>>("counts", NO_COUNTS, (f) => f.friendCounts, () => api.friendCounts());

/** Abre un enlace fuera de la app (en el navegador de desarrollo, en otra pestaña). */
export function openLink(url: string, onError: (e: unknown) => void): void {
  if (inTauri()) void api.openLink(url).catch(onError);
  else if (url.startsWith("https://")) window.open(url, "_blank", "noopener");
}
