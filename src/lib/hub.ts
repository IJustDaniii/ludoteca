// Datos que rodean a la biblioteca (amigos, perfil y estado local de Steam).
// En la app vienen del backend; en el navegador de desarrollo se pueden inyectar con
// window.__LUDOTECA_FIXTURE__ para probar y comparar pantallas sin tocar datos reales.
import { useEffect, useState } from "react";
import { api, demoCount, inTauri, type Friends, type LocalSteam, type Person } from "../api";
import { useDataVersion } from "./remoteImage";
import type { Game } from "../types";

export interface Fixture {
  games?: Game[];
  profile?: Person;
  local?: LocalSteam;
  friendCounts?: Record<string, number>;
  friends?: Record<string, Friends>;
}

export function fixture(): Fixture | undefined {
  if (typeof window === "undefined" || demoCount() === null) return undefined;
  return (window as unknown as { __LUDOTECA_FIXTURE__?: Fixture }).__LUDOTECA_FIXTURE__;
}

function useLoad<T>(key: string, fallback: T, sample: (f: Fixture) => T | undefined, load: () => Promise<T>): T {
  const [state, setState] = useState<{ key: string; value: T } | null>(null);
  const v = useDataVersion();
  useEffect(() => {
    const f = fixture();
    if (f || demoCount() !== null || !inTauri()) {
      setState({ key, value: (f && sample(f)) ?? fallback });
      return;
    }
    let off = false;
    load().then((value) => { if (!off) setState({ key, value }); }).catch(() => undefined);
    return () => { off = true; };
    // Solo se vuelve a pedir cuando cambia la clave o tras una precarga.
  }, [key, v]);
  return state?.key === key ? state.value : fallback;
}

const NO_LOCAL: LocalSteam = { queued: [], cloud: [], downloaded: 0 };
const NO_COUNTS: Record<string, number> = {};

export const useFriends = (id: string) => useLoad<Friends | null>(`friends/${id}`, null, (f) => f.friends?.[id], () => api.gameFriends(id));
export const useProfile = () => useLoad<Person | null>("profile", null, (f) => f.profile, () => api.steamProfile());
export const useLocalSteam = () => useLoad<LocalSteam>("local", NO_LOCAL, (f) => f.local, () => api.steamLocal());
export const useFriendCounts = () => useLoad<Record<string, number>>("counts", NO_COUNTS, (f) => f.friendCounts, () => api.friendCounts());
