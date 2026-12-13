import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { generateLibrary } from "./data/sample";
import { api, demoCount, errText, inTauri } from "./api";
import { fixture } from "./lib/hub";
import { es, type Key } from "./i18n/es";
import { en } from "./i18n/en";
import { defaultSort, emptyFilters, type Filters, type Sort } from "./lib/filter";
import type { Game, Lang } from "./types";

export type DemoState = "normal" | "loading" | "empty" | "error";
export type DialogKind = "add" | "scan" | null;

interface Prefs {
  theme: "dark" | "light";
  lang: Lang;
  view: "grid" | "list";
  size: number;
  sort: Sort;
  syncHours: number;
  cacheMb: number;
  startMinimized: boolean;
  closeToTray: boolean;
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
  closeToTray: false,
};

const PREFS_KEY = "ludoteca.prefs";

function loadPrefs(): Prefs {
  try {
    return { ...defaultPrefs, ...(JSON.parse(localStorage.getItem(PREFS_KEY) ?? "{}") as Partial<Prefs>) };
  } catch {
    return defaultPrefs;
  }
}

/** Ajustes que también necesita el lado Rust (bandeja, arranque minimizado). */
/** Campos que no se guardan como edición (los gestionan otras operaciones). */
const LOCAL_ONLY = new Set(["achievementsSource", "minutes", "achievements", "sessions", "cover", "banner", "logo"]);

const BACKEND_PREFS = ["closeToTray", "startMinimized"] as const;

interface Store {
  games: Game[];
  loaded: boolean;
  /** true = datos de ejemplo en memoria (desarrollo o ?games=N). */
  demo: boolean;
  reload: () => Promise<void>;
  updateGame: (id: string, patch: Partial<Game> | ((g: Game) => Game)) => Promise<void>;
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
  running: Set<string>;
  launch: (id: string) => Promise<void>;
  dialog: DialogKind;
  setDialog: (d: DialogKind) => void;
  /** Cambia cuando cambian los logros o sesiones de algún juego: las fichas vuelven a pedir el detalle. */
  detailVersion: number;
  /** Ejecuta una operación del backend; si falla, avisa con un aviso en pantalla. */
  run: <T>(fn: () => Promise<T>, refreshDetail?: boolean) => Promise<T | undefined>;
}

const Ctx = createContext<Store | null>(null);

export function StoreProvider({ children }: { children: ReactNode }) {
  const demo = useMemo(() => demoCount() !== null, []);
  const [games, setGames] = useState<Game[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [filters, setFilters] = useState<Filters>(emptyFilters);
  const [query, setQuery] = useState("");
  const [prefs, setPrefsState] = useState<Prefs>(loadPrefs);
  const [demoState, setDemoState] = useState<DemoState>("normal");
  const [toasts, setToasts] = useState<{ id: number; message: string }[]>([]);
  const [running, setRunning] = useState<Set<string>>(new Set());
  const [dialog, setDialog] = useState<DialogKind>(null);
  const [detailVersion, setDetailVersion] = useState(0);
  const nextId = useRef(1);
  const imagesDir = useRef("");

  useEffect(() => {
    localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
    document.documentElement.dataset.theme = prefs.theme;
    document.documentElement.lang = prefs.lang;
  }, [prefs]);

  const toast = useCallback((message: string) => {
    const id = nextId.current++;
    setToasts((t) => [...t, { id, message }]);
    window.setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), 3500);
  }, []);

  const reload = useCallback(async () => {
    if (demo) return;
    try {
      setGames(await api.library(imagesDir.current));
    } catch (e) {
      toast(errText(e));
    }
  }, [demo, toast]);

  // Carga inicial.
  useEffect(() => {
    let off = false;
    void (async () => {
      if (demo) {
        setGames(fixture()?.games ?? generateLibrary(demoCount() ?? undefined));
        setLoaded(true);
        return;
      }
      try {
        const info = await api.info();
        imagesDir.current = info.imagesDir;
        const [lib, settings, run] = await Promise.all([api.library(info.imagesDir), api.getSettings(), api.running()]);
        if (off) return;
        setGames(lib);
        setRunning(new Set(run));
        setPrefsState((p) => ({ ...p, closeToTray: settings.closeToTray === "true", startMinimized: settings.startMinimized === "true" }));
      } catch (e) {
        toast(errText(e));
      }
      if (!off) setLoaded(true);
    })();
    return () => {
      off = true;
    };
  }, [demo, toast]);

  // El rastreador avisa cuando empieza y termina un juego.
  useEffect(() => {
    if (demo || !inTauri()) return;
    let un: (() => void) | undefined;
    void api
      .onGameState((p) => {
        setRunning((r) => {
          const n = new Set(r);
          if (p.running) n.add(p.id);
          else n.delete(p.id);
          return n;
        });
        if (!p.running) {
          void reload();
          setDetailVersion((v) => v + 1);
        }
      })
      .then((u) => {
        un = u;
      });
    return () => un?.();
  }, [demo, reload]);

  const setPrefs = useCallback(
    (patch: Partial<Prefs>) => {
      setPrefsState((p) => ({ ...p, ...patch }));
      if (!demo) for (const k of BACKEND_PREFS) if (k in patch) void api.setSetting(k, String(patch[k])).catch((e) => toast(errText(e)));
    },
    [demo, toast],
  );

  const run = useCallback(
    async <T,>(fn: () => Promise<T>, refreshDetail = false): Promise<T | undefined> => {
      try {
        const r = await fn();
        await reload();
        if (refreshDetail) setDetailVersion((v) => v + 1);
        return r;
      } catch (e) {
        toast(errText(e));
        await reload();
        return undefined;
      }
    },
    [reload, toast],
  );

  const updateGame = useCallback(
    async (id: string, patch: Partial<Game> | ((g: Game) => Game)) => {
      setGames((all) => all.map((g) => (g.id === id ? (typeof patch === "function" ? patch(g) : { ...g, ...patch }) : g)));
      if (demo || typeof patch === "function") return;
      const edit = Object.fromEntries(Object.entries(patch).filter(([k]) => !LOCAL_ONLY.has(k)));
      if (Object.keys(edit).length) await run(() => api.saveEdit(id, edit));
    },
    [demo, run],
  );

  const t = useCallback(
    (key: Key, vars?: Record<string, string | number>) => {
      let s: string = (prefs.lang === "en" ? en[key] : undefined) ?? es[key];
      if (vars) for (const [k, v] of Object.entries(vars)) s = s.replace(`{${k}}`, String(v));
      return s;
    },
    [prefs.lang],
  );

  const launch = useCallback(
    async (id: string) => {
      if (demo) {
        toast(t("demo.action"));
        return;
      }
      try {
        await api.launch(id);
      } catch (e) {
        toast(errText(e));
      }
    },
    [demo, toast, t],
  );

  const value = useMemo<Store>(
    () => ({ games, loaded, demo, reload, updateGame, filters, setFilters, query, setQuery, prefs, setPrefs, demoState, setDemoState, toast, toasts, t, running, launch, dialog, setDialog, detailVersion, run }),
    [games, loaded, demo, reload, updateGame, filters, query, prefs, setPrefs, demoState, toast, toasts, t, running, launch, dialog, detailVersion, run],
  );
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useStore(): Store {
  const s = useContext(Ctx);
  if (!s) throw new Error("StoreProvider ausente");
  return s;
}
