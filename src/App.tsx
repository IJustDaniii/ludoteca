import { StoreProvider, useStore } from "./store";
import { useRoute } from "./router";
import { UpdaterContext, useUpdaterState } from "./useUpdater";
import { installUpdate } from "./updater";
import { useEffect, useRef, useState } from "react";
import { api, errText } from "./api";
import { Sidebar, StatusBar, TopBar } from "./components/Shell";
import { Toasts } from "./components/bits";
import { AddGameDialog, ScanDialog } from "./components/Dialogs";
import { Home } from "./pages/Home";
import { GamePage } from "./pages/Game";
import { AchievementsPage, Collections, Favorites, Library, Recent } from "./pages/Lists";
import { Stats } from "./pages/Stats";
import { Settings } from "./pages/Settings";

function Shell() {
  const route = useRoute();
  const { t, dialog, loaded, demo, reload, toast } = useStore();
  const upd = useUpdaterState();
  const search = useRef<HTMLInputElement>(null);
  const [sideOpen, setSideOpen] = useState(false);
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

  return (
    <UpdaterContext.Provider value={upd}>
      <div className={sideOpen ? "shell side-open" : "shell"} onClick={(e) => { if ((e.target as HTMLElement).closest(".sidebar a, .sidebar .side-row")) setSideOpen(false); }}>
        <TopBar route={route} search={search} onMenu={() => setSideOpen((o) => !o)} />
        <Sidebar route={route} search={search} />
        <div className="main">
          {upd.info?.ready && (
            <div className="banner-update" role="status">
              <strong>{t("settings.updates.ready")}</strong>
              <span>{t("settings.updates.readytext", { v: upd.info.version })}</span>
              <button className="btn primary" onClick={() => void installUpdate(true)}>{t("settings.updates.restart")}</button>
            </div>
          )}
          <main className="content" id="content">
            {route.name === "home" && <Home />}
            {route.name === "library" && <Library />}
            {route.name === "recent" && <Recent />}
            {route.name === "favorites" && <Favorites />}
            {route.name === "collections" && <Collections id={route.id} />}
            {route.name === "achievements" && <AchievementsPage />}
            {route.name === "stats" && <Stats />}
            {route.name === "settings" && <Settings />}
            {route.name === "game" && <GamePage id={route.id} tab={route.tab} />}
          </main>
        </div>
        <StatusBar />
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
