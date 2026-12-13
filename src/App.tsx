import { StoreProvider, useStore } from "./store";
import { useRoute } from "./router";
import { UpdaterContext, useUpdaterState } from "./useUpdater";
import { useEffect, useRef } from "react";
import { api, errText } from "./api";
import { BottomBar, Sidebar, TitleBar } from "./components/Frame";
import { Toasts } from "./components/bits";
import { AddGameDialog, ScanDialog } from "./components/Dialogs";
import { LibraryHome } from "./pages/LibraryHome";
import { GamePage } from "./pages/Game";
import { AchievementsPage, Collections, Favorites, Recent } from "./pages/Lists";
import { Stats } from "./pages/Stats";
import { Settings } from "./pages/Settings";

function Shell() {
  const route = useRoute();
  const { dialog, loaded, demo, reload, toast } = useStore();
  const upd = useUpdaterState();
  const search = useRef<HTMLInputElement>(null);
  const synced = useRef(false);

  // Al abrir: sincroniza solo si pasó el intervalo (6 h por defecto). Si no toca, no se hace ninguna petición.
  useEffect(() => {
    if (!loaded || demo || synced.current) return;
    synced.current = true;
    api.syncAll(false).then(async (r) => {
      if (r.skipped) return;
      await reload();
      if (r.errors.length) toast(r.errors.join(" · "));
    }).catch((e) => toast(errText(e)));
  }, [loaded, demo, reload, toast]);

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
