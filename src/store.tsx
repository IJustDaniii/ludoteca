import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { generateLibrary } from "./data/sample";
import { es, type Key } from "./i18n/es";
import { en } from "./i18n/en";
import { defaultSort, emptyFilters, type Filters, type Sort } from "./lib/filter";
import type { Game, Lang } from "./types";

export type DemoState = "normal" | "loading" | "empty" | "error";

interface Prefs {
  theme: "dark" | "light";
  lang: Lang;
  view: "grid" | "list";
  size: number;
  sort: Sort;
  syncHours: number;
  cacheMb: number;
  startMinimized: boolean;
}

const defaultPrefs: Prefs = {
  theme: "dark",
  lang: "es",
  view: "grid",
  size: 160,
  sort: defaultSort,
  syncHours: 6,
  cacheMb: 500,
  startMinimized: false,
};

const PREFS_KEY = "ludoteca.prefs";

function loadPrefs(): Prefs {
  try {
    return { ...defaultPrefs, ...(JSON.parse(localStorage.getItem(PREFS_KEY) ?? "{}") as Partial<Prefs>) };
  } catch {
    return defaultPrefs;
  }
}

interface Store {
  games: Game[];
  updateGame: (id: string, patch: Partial<Game> | ((g: Game) => Game)) => void;
  filters: Filters;
  setFilters: (f: Filters) => void;
  query: string;
  setQuery: (q: string) => void;
  prefs: Prefs;
  setPrefs: (patch: Partial<Prefs>) => void;
  demoState: DemoState;
  setDemoState: (s: DemoState) => void;
  toast: (message: string) => void;
  toasts: { id: number; message: string }[];
  t: (key: Key, vars?: Record<string, string | number>) => string;
}

const Ctx = createContext<Store | null>(null);

export function StoreProvider({ children }: { children: ReactNode }) {
  const [games, setGames] = useState<Game[]>(() => {
    const n = Number(new URLSearchParams(window.location.search).get("games"));
    return generateLibrary(Number.isFinite(n) && n > 0 ? Math.min(n, 5000) : undefined);
  });
  const [filters, setFilters] = useState<Filters>(emptyFilters);
  const [query, setQuery] = useState("");
  const [prefs, setPrefsState] = useState<Prefs>(loadPrefs);
  const [demoState, setDemoState] = useState<DemoState>("normal");
  const [toasts, setToasts] = useState<{ id: number; message: string }[]>([]);
  const nextId = useRef(1);

  useEffect(() => {
    localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
    document.documentElement.dataset.theme = prefs.theme;
    document.documentElement.lang = prefs.lang;
  }, [prefs]);

  const setPrefs = useCallback((patch: Partial<Prefs>) => setPrefsState((p) => ({ ...p, ...patch })), []);

  const updateGame = useCallback((id: string, patch: Partial<Game> | ((g: Game) => Game)) => {
    setGames((all) => all.map((g) => (g.id === id ? (typeof patch === "function" ? patch(g) : { ...g, ...patch }) : g)));
  }, []);

  const toast = useCallback((message: string) => {
    const id = nextId.current++;
    setToasts((t) => [...t, { id, message }]);
    window.setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), 3500);
  }, []);

  const t = useCallback(
    (key: Key, vars?: Record<string, string | number>) => {
      let s: string = (prefs.lang === "en" ? en[key] : undefined) ?? es[key];
      if (vars) for (const [k, v] of Object.entries(vars)) s = s.replace(`{${k}}`, String(v));
      return s;
    },
    [prefs.lang],
  );

  const value = useMemo<Store>(
    () => ({ games, updateGame, filters, setFilters, query, setQuery, prefs, setPrefs, demoState, setDemoState, toast, toasts, t }),
    [games, updateGame, filters, query, prefs, setPrefs, demoState, toast, toasts, t],
  );
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useStore(): Store {
  const s = useContext(Ctx);
  if (!s) throw new Error("StoreProvider ausente");
  return s;
}
