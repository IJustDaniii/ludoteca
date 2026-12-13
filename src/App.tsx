import { StoreProvider, useStore } from "./store";
import { useRoute } from "./router";
import { UpdaterContext, useUpdaterState } from "./useUpdater";
import { useEffect, useRef, useState } from "react";
import { api, errText } from "./api";
import { forgetAll } from "./lib/remoteImage";
import { PreloadScreen } from "./components/Preload";
import { BottomBar, Sidebar, TitleBar } from "./components/Frame";
import { Toasts } from "./components/bits";
import { AddGameDialog } from "./components/AddGame";
import { ScanDialog } from "./components/Dialogs";
import { LibraryHome } from "./pages/LibraryHome";
import { GamePage } from "./pages/Game";
import { AchievementsPage, Collections, Favorites, Recent } from "./pages/Lists";
import { Stats } from "./pages/Stats";
import { Settings } from "./pages/Settings";

function Shell() {
  const route = useRoute();
  const { dialog, loaded, demo, run, toast } = useStore();
  const upd = useUpdaterState();
  const search = useRef<HTMLInputElement>(null);
  const synced = useRef(false);
  const [blocking, setBlocking] = useState(false);

  // Al abrir: sincroniza si toca y deja guardado lo que falte (logros, iconos, portadas, fondos).
  // La primera vez se hace con una pantalla de carga; después, en segundo plano. Sin nada pendiente
  // no sale ninguna petición.
  useEffect(() => {
    if (!loaded || demo || synced.current) return;
    synced.current = true;
    void (async () => {
      try {
        if (await api.preloadStatus()) setBlocking(true);
        const r = await api.preload();
        if (r?.errors.length) toast(r.errors.join(" · "));
      } catch (e) {
        toast(errText(e));
      }
      setBlocking(false);
      forgetAll();
      await run(() => Promise.resolve(), true);
    })();
  }, [loaded, demo, run, toast]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement;
      const typing = el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT" || el.isContentEditable;
      if ((e.key === "/" && !typing) || (e.key.toLowerCase() === "k" && (e.ctrlKey || e.metaKey))) {
        e.preventDefault();
        search.current?.focus();
        search.current?.select();
      } else if (e.key === "Escape" && !typing && !e.defaultPrevented && /^#\/game\/[^/]+$/.test(window.location.hash)) {
        window.history.back();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <UpdaterContext.Provider value={upd}>
      <div className="app">
        <TitleBar route={route} />
        <div className="app-body">
          <Sidebar route={route} search={search} />
          <main className="view" id="content">
            {(route.name === "home" || route.name === "library") && <LibraryHome />}
            {route.name === "recent" && <Recent />}
            {route.name === "favorites" && <Favorites />}
            {route.name === "collections" && <Collections id={route.id} />}
            {route.name === "achievements" && <AchievementsPage />}
            {route.name === "stats" && <Stats />}
            {route.name === "settings" && <Settings />}
            {route.name === "game" && <GamePage id={route.id} tab={route.tab} />}
          </main>
        </div>
        <BottomBar />
        {dialog === "add" && <AddGameDialog />}
        {dialog === "scan" && <ScanDialog />}
        <Toasts />
        {blocking && <PreloadScreen onSkip={() => setBlocking(false)} />}
      </div>
    </UpdaterContext.Provider>
  );
}

export function App() {
  return (
    <StoreProvider>
      <Shell />
    </StoreProvider>
  );
}
